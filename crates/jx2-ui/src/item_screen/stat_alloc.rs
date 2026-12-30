use super::controller::{has_legacy_image, widget_image_sprite};
use super::tooltip::TOOLTIP_FONT;
use super::{
    is_f3_screen_hash, topmost_item_screen, ItemScreenController, DEFAULT_STAT_CAP,
    FATIGUE_LOCK_SECS,
};
use crate::event::Modifiers;
use crate::geometry::{PointI, RectI};
use crate::render::draw_list::{append_solid_box, DrawItem, DrawList, UiQuad, UiTextCmd};
use crate::shell::{DawnUiShell, OpenScreen, ShellResult};
use crate::tree::{WidgetFlags, WidgetId};
use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, LocalStatAllocationState};
use std::sync::Arc;

const STAT_COUNT: usize = 5;
const STAT_LABELS: [&str; STAT_COUNT] = ["Str", "Dex", "Eng", "Vit", "Ins"];
/// Action emitted by [`StatAllocationDraft`] for screen host dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatAllocationAction {
    #[default]
    None,
    FatigueBlocked,
    Confirm {
        deltas: [i16; STAT_COUNT],
    },
    Cancel,
}

/// Two-phase local draft state machine matching `KUiPlayerAttributePad` (`0x007337c0..0x007345e1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StatAllocationDraft {
    /// `None` when idle (`-1` in legacy); `Some(n)` when staging points locally.
    pub draft_remain: Option<i32>,
    pub draft_base: [i32; STAT_COUNT],
    pub fatigue_warning: bool,
    pub shift_bulk_stat: Option<usize>,
}

impl StatAllocationDraft {
    /// Returns `true` when `+`/`-` allocation controls are visible (`0x00733900`).
    #[must_use]
    pub fn controls_visible(state: &LocalStatAllocationState) -> bool {
        state.external_injury <= 0 && state.internal_injury <= 0
    }

    /// Returns `true` when anti-addiction fatigue blocks client stat staging (`0x00734160`).
    #[must_use]
    pub fn is_fatigued(state: &LocalStatAllocationState) -> bool {
        state.anti_addiction.kind != 0 && state.anti_addiction.value_lo >= FATIGUE_LOCK_SECS
    }

    /// Effective per-stat allocation cap (`350` default or positive reborn override).
    #[must_use]
    pub fn stat_cap(state: &LocalStatAllocationState) -> i32 {
        state
            .reborn_stat_cap
            .filter(|&cap| cap > 0)
            .unwrap_or(DEFAULT_STAT_CAP)
    }

    /// Stages `+count` points onto stat `idx` locally without mutating confirmed stats or sending packets.
    pub fn on_add(
        &mut self,
        state: &LocalStatAllocationState,
        idx: usize,
        count: i32,
    ) -> StatAllocationAction {
        if idx >= STAT_COUNT || count <= 0 || !Self::controls_visible(state) {
            return StatAllocationAction::None;
        }
        if Self::is_fatigued(state) {
            self.fatigue_warning = true;
            return StatAllocationAction::FatigueBlocked;
        }
        self.fatigue_warning = false;
        let Some(confirmed_remain) = state.confirmed_remain_points.filter(|&r| r > 0) else {
            return StatAllocationAction::None;
        };

        let current_remain = self.draft_remain.unwrap_or(confirmed_remain);
        let current_stat = if self.draft_remain.is_some() {
            self.draft_base[idx]
        } else {
            state.confirmed_base_stats[idx]
        };
        let cap = Self::stat_cap(state);
        let room_to_cap = (cap - current_stat).max(0);
        let add = count.min(current_remain).min(room_to_cap);
        if add > 0 {
            if self.draft_remain.is_none() {
                self.draft_base = state.confirmed_base_stats;
            }
            self.draft_remain = Some(current_remain - add);
            self.draft_base[idx] += add;
        }
        self.shift_bulk_stat = None;
        StatAllocationAction::None
    }

    /// Unstages 1 point from stat `idx`; cancels the draft if all staged points are undone (`0x007342e0`).
    pub fn on_sub(&mut self, state: &LocalStatAllocationState, idx: usize) -> StatAllocationAction {
        if idx >= STAT_COUNT || !Self::controls_visible(state) {
            return StatAllocationAction::None;
        }
        if Self::is_fatigued(state) {
            self.fatigue_warning = true;
            return StatAllocationAction::FatigueBlocked;
        }
        self.fatigue_warning = false;
        let Some(remain) = self.draft_remain else {
            return StatAllocationAction::None;
        };
        let Some(confirmed_remain) = state.confirmed_remain_points else {
            return StatAllocationAction::None;
        };
        if self.draft_base[idx] > state.confirmed_base_stats[idx] {
            self.draft_base[idx] -= 1;
            let next_remain = remain + 1;
            self.draft_remain = Some(next_remain);
            if next_remain >= confirmed_remain {
                return self.on_cancel();
            }
        }
        StatAllocationAction::None
    }

    /// Clears any active local draft and returns [`StatAllocationAction::Cancel`] when drafting (`0x00734080`).
    pub fn on_cancel(&mut self) -> StatAllocationAction {
        self.shift_bulk_stat = None;
        self.fatigue_warning = false;
        if self.draft_remain.take().is_some() {
            self.draft_base = [0; STAT_COUNT];
            StatAllocationAction::Cancel
        } else {
            StatAllocationAction::None
        }
    }

    /// Finalizes staged positive deltas and clears local draft (`0x00734400`).
    pub fn on_confirm(&mut self, state: &LocalStatAllocationState) -> StatAllocationAction {
        let Some(draft_remain) = self.draft_remain.take() else {
            return StatAllocationAction::None;
        };
        let draft_base = std::mem::take(&mut self.draft_base);
        self.fatigue_warning = false;
        self.shift_bulk_stat = None;

        let Some(confirmed_remain) = state.confirmed_remain_points.filter(|&r| r > 0) else {
            return StatAllocationAction::None;
        };
        if draft_remain >= confirmed_remain {
            return StatAllocationAction::None;
        }
        let mut deltas = [0i16; STAT_COUNT];
        for (idx, delta) in deltas.iter_mut().enumerate() {
            let diff =
                (draft_base[idx] - state.confirmed_base_stats[idx]).clamp(0, i32::from(i16::MAX));
            *delta = diff as i16;
        }
        if deltas.iter().any(|&d| d > 0) {
            StatAllocationAction::Confirm { deltas }
        } else {
            StatAllocationAction::None
        }
    }
}

const STAT_COLOR: [u8; 3] = [238, 224, 196];
const DRAFT_COLOR: [u8; 3] = [148, 224, 168];
const WARN_COLOR: [u8; 3] = [240, 110, 110];
const BTN_FILL: [u8; 4] = [28, 34, 48, 255];
const BTN_DISABLED_FILL: [u8; 4] = [20, 24, 34, 255];
const BTN_BORDER: [u8; 4] = [104, 118, 142, 255];
const BTN_TEXT: [u8; 3] = [235, 235, 235];
const BTN_DISABLED_TEXT: [u8; 3] = [120, 128, 140];
#[derive(Debug, Clone, Copy)]
pub(super) struct StatAllocationGeometry {
    pub(super) header_remain: RectI,
    pub(super) header_status: RectI,
    pub(super) stat_labels: [RectI; STAT_COUNT],
    pub(super) sub_buttons: [RectI; STAT_COUNT],
    pub(super) add_buttons: [RectI; STAT_COUNT],
    pub(super) confirm_button: RectI,
    pub(super) cancel_button: RectI,
}

impl StatAllocationGeometry {
    fn for_screen(screen: &OpenScreen, panel: RectI) -> Self {
        if !has_legacy_image(screen) {
            return Self::new(panel);
        }
        let widget_rect = |name: &str| {
            screen
                .tree
                .find(name)
                .and_then(|id| screen.tree.widget(id))
                .map(|w| w.absolute)
        };
        let Some(add_rect) = widget_rect("AddAttrBtns") else {
            return Self::new(panel);
        };
        let Some(sub_rect) = widget_rect("DecAttrBtns") else {
            return Self::new(panel);
        };
        let confirm_button = widget_rect("BtnAttribPointModifyOK")
            .unwrap_or_else(|| RectI::new(panel.x + 16, panel.bottom() - 48, 60, 22));
        let cancel_button = widget_rect("BtnAttribPointModifyCancel")
            .unwrap_or_else(|| RectI::new(confirm_button.right() + 8, confirm_button.y, 60, 22));

        let btn_h = add_rect.height.max(14);
        let btn_w = add_rect.width.max(14);
        let sub_w = sub_rect.width.max(14);
        let step = screen
            .tree
            .find("TextAttrs")
            .and_then(|id| screen.tree.widget(id))
            .and_then(|w| w.props.get_i32("_YOffset"))
            .filter(|&y| y > 0)
            .unwrap_or_else(|| {
                ((confirm_button.y - add_rect.y - 6) / (STAT_COUNT as i32)).clamp(btn_h + 2, 26)
            });
        let label_left = panel.x + 16;
        let label_right = sub_rect.x.min(add_rect.x) - 4;
        let label_w = (label_right - label_left).max(60);

        let mut stat_labels = [RectI::default(); STAT_COUNT];
        let mut sub_buttons = [RectI::default(); STAT_COUNT];
        let mut add_buttons = [RectI::default(); STAT_COUNT];
        for i in 0..STAT_COUNT {
            let row_y = add_rect.y + (i as i32) * step;
            stat_labels[i] = RectI::new(label_left, row_y, label_w, btn_h);
            sub_buttons[i] = RectI::new(sub_rect.x, row_y, sub_w, btn_h);
            add_buttons[i] = RectI::new(add_rect.x, row_y, btn_w, btn_h);
        }

        let header_remain = widget_rect("AttribPoint")
            .map(|r| {
                RectI::new(
                    r.x.max(panel.x + 16),
                    r.y,
                    r.width.max(76),
                    r.height.max(16),
                )
            })
            .unwrap_or_else(|| RectI::new(label_left, add_rect.y - 22, 84, 16));
        let header_status = RectI::new(
            panel.x + 16,
            confirm_button.bottom() + 4,
            (panel.width - 28).max(40),
            16,
        );

        Self {
            header_remain,
            header_status,
            stat_labels,
            sub_buttons,
            add_buttons,
            confirm_button,
            cancel_button,
        }
    }

    pub(super) fn new(panel: RectI) -> Self {
        let mut stat_labels = [RectI::default(); STAT_COUNT];
        let mut sub_buttons = [RectI::default(); STAT_COUNT];
        let mut add_buttons = [RectI::default(); STAT_COUNT];
        for i in 0..STAT_COUNT {
            let row_y = panel.y + 14 + (i as i32) * 13;
            stat_labels[i] = RectI::new(panel.x + 4, row_y, 184, 13);
            sub_buttons[i] = RectI::new(panel.x + 194, row_y, 20, 12);
            add_buttons[i] = RectI::new(panel.x + 218, row_y, 20, 12);
        }
        Self {
            header_remain: RectI::new(panel.x + 4, panel.y, 92, 14),
            header_status: RectI::new(panel.x + 98, panel.y, (panel.width - 102).max(0), 14),
            stat_labels,
            sub_buttons,
            add_buttons,
            confirm_button: RectI::new(panel.x + 4, panel.y + 80, 114, 15),
            cancel_button: RectI::new(panel.x + 128, panel.y + 80, 114, 15),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StatHit {
    Add(usize),
    Sub(usize),
    Confirm,
    Cancel,
}

pub(super) fn stat_allocation_hit(
    geom: &StatAllocationGeometry,
    controls_visible: bool,
    cursor: PointI,
) -> Option<StatHit> {
    if controls_visible {
        for i in 0..STAT_COUNT {
            if geom.sub_buttons[i].contains(cursor) {
                return Some(StatHit::Sub(i));
            }
            if geom.add_buttons[i].contains(cursor) {
                return Some(StatHit::Add(i));
            }
        }
    }
    if geom.confirm_button.contains(cursor) {
        return Some(StatHit::Confirm);
    }
    if geom.cancel_button.contains(cursor) {
        return Some(StatHit::Cancel);
    }
    None
}

fn f3_stat_panel(screen: &OpenScreen) -> Option<(WidgetId, RectI)> {
    let id = screen
        .tree
        .find("StatAllocation")
        .or_else(|| screen.tree.find("AttributePad"))?;
    let widget = screen.tree.widget(id)?;
    if widget.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let rect = widget.absolute.intersect(&widget.clip);
    (!rect.is_empty()).then_some((id, rect))
}

pub(super) fn f3_stat_accepts_input(shell: &DawnUiShell) -> bool {
    if shell.has_focused_edit() {
        return false;
    }
    shell.screens().iter().rev().any(|screen| {
        shell.accepts_input(screen.id)
            && is_f3_screen_hash(screen.hash)
            && f3_stat_panel(screen).is_some()
    })
}

fn push_stat_text(
    part: &mut DrawList,
    widget: WidgetId,
    text: &str,
    color: [u8; 3],
    rect: RectI,
    h_align: u8,
    panel_clip: RectI,
) {
    let scissor = rect.intersect(&panel_clip);
    if scissor.is_empty() {
        return;
    }
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text: Arc::from(text),
        font: TOOLTIP_FONT,
        color,
        border: None,
        rect,
        h_align,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

impl ItemScreenController {
    /// Drains the queued F3 stat-allocation action for host packet dispatch.
    pub fn take_stat_action(&mut self) -> StatAllocationAction {
        std::mem::take(&mut self.pending_stat_action)
    }

    /// Stages a Shift-bulk `+count` stat increment into `stat_draft` against the session's confirmed state without mutating confirmed stats.
    pub fn apply_shift_bulk(&mut self, session: &GameSession, idx: usize, count: i32) {
        self.shift_bulk_input.clear();
        let Some(state) = session.local_stat_allocation_state() else {
            self.stat_draft.shift_bulk_stat = None;
            return;
        };
        let action = self.stat_draft.on_add(&state, idx, count);
        self.queue_stat_action(action);
    }

    fn queue_stat_action(&mut self, action: StatAllocationAction) {
        if action != StatAllocationAction::None {
            self.pending_stat_action = action;
        }
    }

    pub(super) fn handle_shift_bulk_input(
        &mut self,
        session: &GameSession,
        event: &InputEvent,
    ) -> Option<ShellResult> {
        let mut result = ShellResult {
            consumed: true,
            ..ShellResult::default()
        };
        match event {
            InputEvent::CharReceived(ch) if ch.is_ascii_digit() => {
                if self.shift_bulk_input.len() < 4 {
                    self.shift_bulk_input.push(*ch);
                }
                result.redraw = true;
                Some(result)
            }
            InputEvent::KeyDown {
                code:
                    KeyCode::Num0
                    | KeyCode::Num1
                    | KeyCode::Num2
                    | KeyCode::Num3
                    | KeyCode::Num4
                    | KeyCode::Num5
                    | KeyCode::Num6
                    | KeyCode::Num7
                    | KeyCode::Num8
                    | KeyCode::Num9
                    | KeyCode::Numpad0
                    | KeyCode::Numpad1
                    | KeyCode::Numpad2
                    | KeyCode::Numpad3
                    | KeyCode::Numpad4
                    | KeyCode::Numpad5
                    | KeyCode::Numpad6
                    | KeyCode::Numpad7
                    | KeyCode::Numpad8
                    | KeyCode::Numpad9,
                ..
            } => Some(result),
            InputEvent::KeyDown {
                code: KeyCode::Backspace,
                ..
            } => {
                self.shift_bulk_input.pop();
                result.redraw = true;
                Some(result)
            }
            InputEvent::KeyDown {
                code: KeyCode::Enter | KeyCode::NumpadEnter,
                is_repeat,
            } => {
                if !is_repeat {
                    if let Some(idx) = self.stat_draft.shift_bulk_stat.take() {
                        if let Ok(count) = self.shift_bulk_input.parse::<i32>() {
                            if count > 0 {
                                self.apply_shift_bulk(session, idx, count);
                            }
                        }
                        self.shift_bulk_input.clear();
                    }
                    result.redraw = true;
                }
                Some(result)
            }
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat,
            } => {
                if !is_repeat {
                    self.stat_draft.shift_bulk_stat = None;
                    self.shift_bulk_input.clear();
                    result.redraw = true;
                }
                Some(result)
            }
            _ => None,
        }
    }

    pub(super) fn handle_f3_stat_click(
        &mut self,
        shell: &DawnUiShell,
        session: &GameSession,
        pointer: PointI,
        modifiers: Modifiers,
    ) -> bool {
        let Some(screen) = topmost_item_screen(shell, pointer) else {
            return false;
        };
        if !is_f3_screen_hash(screen.hash) {
            return false;
        }
        let Some((_, panel_rect)) = f3_stat_panel(screen) else {
            return false;
        };
        if !panel_rect.contains(pointer) {
            return false;
        }
        let state = session.local_stat_allocation_state();
        let controls_visible = state
            .as_ref()
            .is_some_and(StatAllocationDraft::controls_visible);
        let geom = StatAllocationGeometry::for_screen(screen, panel_rect);
        let Some(hit) = stat_allocation_hit(&geom, controls_visible, pointer) else {
            return false;
        };

        match hit {
            StatHit::Add(row_idx) => {
                let idx = row_idx;
                if modifiers.shift {
                    if let Some(state) = state.as_ref() {
                        if StatAllocationDraft::is_fatigued(state) {
                            self.stat_draft.fatigue_warning = true;
                            self.pending_stat_action = StatAllocationAction::FatigueBlocked;
                        } else {
                            self.stat_draft.fatigue_warning = false;
                            self.stat_draft.shift_bulk_stat = Some(idx);
                            self.shift_bulk_input.clear();
                        }
                    }
                } else {
                    self.stat_draft.shift_bulk_stat = None;
                    self.shift_bulk_input.clear();
                    if let Some(state) = state.as_ref() {
                        let action = self.stat_draft.on_add(state, idx, 1);
                        self.queue_stat_action(action);
                    }
                }
            }
            StatHit::Sub(row_idx) => {
                let idx = row_idx;
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
                if let Some(state) = state.as_ref() {
                    let action = self.stat_draft.on_sub(state, idx);
                    self.queue_stat_action(action);
                }
            }
            StatHit::Confirm => {
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
                if let Some(state) = state.as_ref() {
                    let action = self.stat_draft.on_confirm(state);
                    self.queue_stat_action(action);
                }
            }
            StatHit::Cancel => {
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
                let action = self.stat_draft.on_cancel();
                self.queue_stat_action(action);
            }
        }
        true
    }

    pub(super) fn append_f3_stat_allocation(
        &self,
        screen: &OpenScreen,
        session: &GameSession,
        part: &mut DrawList,
    ) {
        let Some((alloc_id, panel_clip)) = f3_stat_panel(screen) else {
            return;
        };
        let legacy_mode = has_legacy_image(screen);
        let geom = StatAllocationGeometry::for_screen(screen, panel_clip);
        let state = session.local_stat_allocation_state();
        let drafting = self.stat_draft.draft_remain.is_some();
        self.append_stat_header(
            part,
            alloc_id,
            panel_clip,
            &geom,
            state.as_ref(),
            legacy_mode,
        );
        let controls_visible = state
            .as_ref()
            .is_some_and(StatAllocationDraft::controls_visible);
        let label_color = if drafting { DRAFT_COLOR } else { STAT_COLOR };
        for (i, label) in STAT_LABELS.iter().enumerate() {
            if !legacy_mode {
                let line = if drafting {
                    format!("{label}: {}", self.stat_draft.draft_base[i])
                } else if let Some(s) = state.as_ref() {
                    format!("{label}: {}", s.effective_stats[i])
                } else {
                    format!("{label}: -")
                };
                push_stat_text(
                    part,
                    alloc_id,
                    &line,
                    label_color,
                    geom.stat_labels[i],
                    0,
                    panel_clip,
                );
            }

            if controls_visible {
                if legacy_mode {
                    let add_key = widget_image_sprite(screen, "AddAttrBtns");
                    let sub_key = widget_image_sprite(screen, "DecAttrBtns");
                    for (btn_rect, key, fallback_label) in [
                        (geom.sub_buttons[i], sub_key, "-"),
                        (geom.add_buttons[i], add_key, "+"),
                    ] {
                        if let Some(key) = key {
                            let scissor = btn_rect.intersect(&panel_clip);
                            if !scissor.is_empty() {
                                part.items.push(DrawItem::Quad(UiQuad {
                                    widget: alloc_id,
                                    key,
                                    dst: btn_rect,
                                    tint: [255, 255, 255, 255],
                                    scissor,
                                    stretch: false,
                                    src: None,
                                }));
                                part.stats.quads += 1;
                            }
                        } else {
                            append_solid_box(
                                part, alloc_id, btn_rect, BTN_FILL, BTN_BORDER, panel_clip,
                            );
                            push_stat_text(
                                part,
                                alloc_id,
                                fallback_label,
                                BTN_TEXT,
                                btn_rect,
                                1,
                                panel_clip,
                            );
                        }
                    }
                } else {
                    for (btn_rect, btn_label) in
                        [(geom.sub_buttons[i], "-"), (geom.add_buttons[i], "+")]
                    {
                        append_solid_box(
                            part, alloc_id, btn_rect, BTN_FILL, BTN_BORDER, panel_clip,
                        );
                        push_stat_text(
                            part, alloc_id, btn_label, BTN_TEXT, btn_rect, 1, panel_clip,
                        );
                    }
                }
            }
        }

        if !legacy_mode {
            self.append_stat_actions(part, alloc_id, panel_clip, &geom, state.as_ref());
        }
    }
    fn append_stat_header(
        &self,
        part: &mut DrawList,
        alloc_id: WidgetId,
        panel_clip: RectI,
        geom: &StatAllocationGeometry,
        state: Option<&LocalStatAllocationState>,
        legacy_mode: bool,
    ) {
        let drafting = self.stat_draft.draft_remain.is_some();

        if !legacy_mode {
            let remain_text = match (self.stat_draft.draft_remain, state) {
                (Some(r), _) => format!("Remain: {r}"),
                (None, Some(s)) => match s.confirmed_remain_points {
                    Some(r) => format!("Remain: {r}"),
                    None => "Remain: -".to_string(),
                },
                (None, None) => "Remain: -".to_string(),
            };
            push_stat_text(
                part,
                alloc_id,
                &remain_text,
                if drafting { DRAFT_COLOR } else { STAT_COLOR },
                geom.header_remain,
                0,
                panel_clip,
            );
        }

        if self.stat_draft.fatigue_warning {
            push_stat_text(
                part,
                alloc_id,
                "Fatigue lock",
                WARN_COLOR,
                geom.header_status,
                2,
                panel_clip,
            );
        } else if let Some(bulk_idx) = self.stat_draft.shift_bulk_stat {
            let label = STAT_LABELS.get(bulk_idx).copied().unwrap_or("?");
            let bulk_text = format!("Bulk {label}: {}_", self.shift_bulk_input);
            push_stat_text(
                part,
                alloc_id,
                &bulk_text,
                DRAFT_COLOR,
                geom.header_status,
                2,
                panel_clip,
            );
        }
    }
    fn append_stat_actions(
        &self,
        part: &mut DrawList,
        alloc_id: WidgetId,
        panel_clip: RectI,
        geom: &StatAllocationGeometry,
        state: Option<&LocalStatAllocationState>,
    ) {
        let drafting = self.stat_draft.draft_remain.is_some();
        let can_confirm = matches!(
            (self.stat_draft.draft_remain, state.and_then(|s| s.confirmed_remain_points)),
            (Some(draft), Some(confirmed)) if confirmed > 0 && draft < confirmed
        );
        let confirm_fill = if can_confirm {
            BTN_FILL
        } else {
            BTN_DISABLED_FILL
        };
        let confirm_text = if can_confirm {
            BTN_TEXT
        } else {
            BTN_DISABLED_TEXT
        };
        append_solid_box(
            part,
            alloc_id,
            geom.confirm_button,
            confirm_fill,
            BTN_BORDER,
            panel_clip,
        );
        push_stat_text(
            part,
            alloc_id,
            "Confirm",
            confirm_text,
            geom.confirm_button,
            1,
            panel_clip,
        );

        let cancel_fill = if drafting {
            BTN_FILL
        } else {
            BTN_DISABLED_FILL
        };
        let cancel_text = if drafting {
            BTN_TEXT
        } else {
            BTN_DISABLED_TEXT
        };
        append_solid_box(
            part,
            alloc_id,
            geom.cancel_button,
            cancel_fill,
            BTN_BORDER,
            panel_clip,
        );
        push_stat_text(
            part,
            alloc_id,
            "Cancel",
            cancel_text,
            geom.cancel_button,
            1,
            panel_clip,
        );
    }
}
