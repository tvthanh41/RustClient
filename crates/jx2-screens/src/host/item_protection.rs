use std::sync::Arc;

use jx2_app::{GameSession, ItemProtectionError, ItemProtectionOutcome, ItemProtectionRequest};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd,
    WidgetFlags, WidgetId,
};

use crate::role_select::{panel_clip_rect, prepend_panel_and_edit_backgrounds};

pub(crate) const F4_PROTECTION_MODAL_HASH: u32 = 0x4A58_3526;
pub(crate) const F4_PROTECT_PW_INPUT: &str = "InputProtectPassword";
pub(crate) const F4_PROTECT_CONFIRM_INPUT: &str = "InputProtectConfirm";
pub(crate) const F4_PROTECT_BTN_GEOM: (i32, i32, i32, i32) = (78, 342, 56, 20);

const F4_PROTECT_CONFIRM_BTN_GEOM: (i32, i32, i32, i32) = (14, 148, 158, 26);
const F4_PROTECT_CANCEL_BTN_GEOM: (i32, i32, i32, i32) = (188, 148, 158, 26);

const F4_PROTECTION_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=230\n\
Top=140\n\
Width=360\n\
Height=196\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=240\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=ITEM PROTECTION\n\
\n\
[InputProtectPassword]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=110\n\
Top=54\n\
Width=226\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
Password=1\n\
MaxLen=8\n\
$Text=\n\
\n\
[InputProtectConfirm]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=110\n\
Top=82\n\
Width=226\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
Password=1\n\
MaxLen=8\n\
$Text=\n";

/// Builds the layout document for the F4 protection password modal (`F4_PROTECTION_MODAL_HASH`).
pub(crate) fn f4_protection_modal_layout() -> LayoutDoc {
    parse_layout(F4_PROTECTION_MODAL_INI, F4_PROTECTION_MODAL_HASH)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum F4ProtectionMode {
    Lock,
    Unlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum F4ProtectionModalOutcome {
    Consumed,
    Confirm,
    Cancel,
}

#[derive(Debug, Default)]
pub(crate) struct F4ProtectionUiState {
    pub mode: Option<F4ProtectionMode>,
    pub local_error: Option<String>,
    pub show_session_outcome: bool,
    pub seen_item_epoch: u64,
    pub seen_owner_dw_id: Option<u32>,
}

impl F4ProtectionUiState {
    pub(crate) fn for_session(session: &GameSession, owner_dw_id: Option<u32>) -> Self {
        Self {
            mode: None,
            local_error: None,
            show_session_outcome: false,
            seen_item_epoch: session.item_session_epoch(),
            seen_owner_dw_id: owner_dw_id,
        }
    }
}

pub(crate) fn f4_protection_button_label(enabled: Option<bool>) -> &'static str {
    if enabled == Some(true) {
        "Unlock"
    } else {
        "Lock"
    }
}

fn mode_for_session(session: &GameSession) -> F4ProtectionMode {
    if session.item_protection_enabled() == Some(true) {
        F4ProtectionMode::Unlock
    } else {
        F4ProtectionMode::Lock
    }
}

pub(crate) fn open_f4_protection_modal(
    shell: &mut DawnUiShell,
    ui: &mut F4ProtectionUiState,
    session: &GameSession,
    owner_dw_id: Option<u32>,
    now_ms: u32,
) -> bool {
    let mode = mode_for_session(session);
    if !shell.open_modal(F4_PROTECTION_MODAL_HASH) {
        return false;
    }
    ui.mode = Some(mode);
    ui.local_error = None;
    ui.show_session_outcome = false;
    ui.seen_item_epoch = session.item_session_epoch();
    ui.seen_owner_dw_id = owner_dw_id;
    clear_f4_protection_modal_inputs(shell);
    if let Some(modal) = shell
        .screens_mut()
        .iter_mut()
        .rev()
        .find(|s| s.hash == F4_PROTECTION_MODAL_HASH)
    {
        if let Some(confirm_id) = modal.tree.find(F4_PROTECT_CONFIRM_INPUT) {
            if let Some(widget) = modal.tree.widget_mut(confirm_id) {
                widget
                    .flags
                    .set(WidgetFlags::HIDDEN, mode != F4ProtectionMode::Lock);
            }
        }
        if let Some(pw_id) = modal.tree.find(F4_PROTECT_PW_INPUT) {
            let _ = modal.focus_edit(pw_id, now_ms);
        }
    }
    true
}

pub(crate) fn clear_f4_protection_modal_inputs(shell: &mut DawnUiShell) {
    if let Some(modal) = shell
        .screens_mut()
        .iter_mut()
        .rev()
        .find(|s| s.hash == F4_PROTECTION_MODAL_HASH)
    {
        for name in [F4_PROTECT_PW_INPUT, F4_PROTECT_CONFIRM_INPUT] {
            if let Some(id) = modal.tree.find(name) {
                modal.clear_edit(id);
                if modal.edits().focused() == Some(id) {
                    let _ = modal.blur_edit();
                }
            }
        }
        // EditInteraction::clear_widget only clears `state` for the focused widget;
        // if an input was blurred before clearing (e.g. Confirm click), reset `state`.
        if modal.edits().focused().is_none() && !modal.edits().state().is_empty() {
            if let Some(id) = modal.tree.find(F4_PROTECT_PW_INPUT) {
                if modal.focus_edit(id, 0) {
                    modal.clear_edit(id);
                    let _ = modal.blur_edit();
                }
            }
        }
    }
}

pub(crate) fn protection_modal_edit_ids(shell: &DawnUiShell) -> [Option<WidgetId>; 2] {
    let Some(modal) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_PROTECTION_MODAL_HASH)
    else {
        return [None, None];
    };
    [
        modal.tree.find(F4_PROTECT_PW_INPUT),
        modal.tree.find(F4_PROTECT_CONFIRM_INPUT),
    ]
}

pub(crate) fn has_active_modal_preedit(shell: &DawnUiShell) -> bool {
    shell
        .screens()
        .last()
        .filter(|s| s.hash == F4_PROTECTION_MODAL_HASH)
        .is_some_and(|modal| {
            let edits = modal.edits();
            edits.focused().is_some() && edits.has_active_preedit()
        })
}

pub(crate) fn close_f4_protection_modal(
    shell: &mut DawnUiShell,
    ui: &mut F4ProtectionUiState,
) -> bool {
    clear_f4_protection_modal_inputs(shell);
    ui.mode = None;
    ui.local_error = None;
    ui.show_session_outcome = false;
    let Some(id) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_PROTECTION_MODAL_HASH)
        .map(|s| s.id)
    else {
        return false;
    };
    shell.close(id).is_some()
}

pub(crate) fn close_f4_protection_ui(
    shell: &mut DawnUiShell,
    ui: &mut F4ProtectionUiState,
) -> bool {
    let closed_modal = close_f4_protection_modal(shell, ui);
    let closed_lock_op = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == jx2_ui::LEGACY_F4_LOCK_OP_HASH)
        .map(|s| s.id)
        .is_some_and(|id| shell.close(id).is_some());
    closed_modal || closed_lock_op
}

pub(crate) fn sync_f4_protection_modal(
    shell: &mut DawnUiShell,
    ui: &mut F4ProtectionUiState,
    session: &GameSession,
    owner_dw_id: Option<u32>,
) {
    let epoch = session.item_session_epoch();
    if epoch != ui.seen_item_epoch || owner_dw_id != ui.seen_owner_dw_id {
        let _ = close_f4_protection_ui(shell, ui);
        ui.seen_item_epoch = epoch;
        ui.seen_owner_dw_id = owner_dw_id;
    }
}

fn read_f4_protection_modal_inputs(shell: &DawnUiShell) -> (String, String) {
    let Some(modal) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_PROTECTION_MODAL_HASH)
    else {
        return (String::new(), String::new());
    };
    let pw = modal
        .tree
        .find(F4_PROTECT_PW_INPUT)
        .map(|id| modal.edit_value(id))
        .unwrap_or_default();
    let confirm = modal
        .tree
        .find(F4_PROTECT_CONFIRM_INPUT)
        .map(|id| modal.edit_value(id))
        .unwrap_or_default();
    (pw, confirm)
}

pub(crate) fn submit_f4_protection_modal(
    shell: &mut DawnUiShell,
    session: &mut GameSession,
    ui: &mut F4ProtectionUiState,
) {
    if session.pending_item_protection().is_some() {
        ui.local_error = None;
        ui.show_session_outcome = true;
        return;
    }
    let mode = ui.mode.unwrap_or_else(|| mode_for_session(session));
    let (pw, confirm) = read_f4_protection_modal_inputs(shell);
    let request = match mode {
        F4ProtectionMode::Lock => ItemProtectionRequest::Enable {
            password: &pw,
            confirm_password: &confirm,
        },
        F4ProtectionMode::Unlock => ItemProtectionRequest::Unlock { password: &pw },
    };
    match session.request_item_protection(request) {
        Ok(()) => {
            clear_f4_protection_modal_inputs(shell);
            ui.local_error = None;
            ui.show_session_outcome = true;
        }
        Err(err) => {
            ui.local_error = Some(format_protection_error(err));
        }
    }
}

pub(crate) fn handle_f4_protection_modal_click(
    shell: &DawnUiShell,
    cursor: PointI,
) -> Option<F4ProtectionModalOutcome> {
    let modal = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_PROTECTION_MODAL_HASH)?;
    if !shell.accepts_input(modal.id) {
        return None;
    }
    let (root, panel_clip) = panel_clip_rect(modal, shell.viewport())?;
    if !panel_clip.contains(cursor) {
        return None;
    }
    let (_, confirm_clip) = clipped_rect(root, panel_clip, F4_PROTECT_CONFIRM_BTN_GEOM);
    if !confirm_clip.is_empty() && confirm_clip.contains(cursor) {
        return Some(F4ProtectionModalOutcome::Confirm);
    }
    let (_, cancel_clip) = clipped_rect(root, panel_clip, F4_PROTECT_CANCEL_BTN_GEOM);
    if !cancel_clip.is_empty() && cancel_clip.contains(cursor) {
        return Some(F4ProtectionModalOutcome::Cancel);
    }
    Some(F4ProtectionModalOutcome::Consumed)
}

pub(crate) fn draw_f4_protection_modal(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    ui: &F4ProtectionUiState,
) {
    let Some((root, panel_clip)) = prepend_panel_and_edit_backgrounds(
        screen,
        part,
        viewport,
        [20, 24, 36, 255],
        [136, 154, 184, 255],
        &[F4_PROTECT_PW_INPUT, F4_PROTECT_CONFIRM_INPUT],
    ) else {
        return;
    };

    let mode = ui.mode.unwrap_or_else(|| mode_for_session(session));
    let subtitle = match mode {
        F4ProtectionMode::Lock => "Set protection password (3-8 chars)",
        F4ProtectionMode::Unlock => "Verify protection password to unlock",
    };
    let (sub_rect, sub_clip) = clipped_rect(root, panel_clip, (14, 30, 332, 18));
    if !sub_clip.is_empty() {
        push_text(
            part,
            screen.root,
            subtitle,
            [212, 224, 242],
            sub_rect,
            sub_clip,
            0,
        );
    }

    let (pw_rect, pw_clip) = clipped_rect(root, panel_clip, (14, 54, 92, 20));
    if !pw_clip.is_empty() {
        push_text(
            part,
            screen.root,
            "Password:",
            [220, 228, 240],
            pw_rect,
            pw_clip,
            0,
        );
    }
    if mode == F4ProtectionMode::Lock {
        let (cfg_rect, cfg_clip) = clipped_rect(root, panel_clip, (14, 82, 92, 20));
        if !cfg_clip.is_empty() {
            push_text(
                part,
                screen.root,
                "Confirm:",
                [220, 228, 240],
                cfg_rect,
                cfg_clip,
                0,
            );
        }
    }

    if session.item_session_epoch() == ui.seen_item_epoch {
        let status: Option<(String, [u8; 3])> = if session.pending_item_protection().is_some() {
            Some(("Request pending...".into(), [248, 216, 124]))
        } else if let Some(err) = ui.local_error.as_deref() {
            Some((err.to_string(), [255, 148, 148]))
        } else if ui.show_session_outcome {
            session
                .last_item_protection_outcome()
                .map(format_protection_outcome)
        } else {
            None
        };
        if let Some((text, color)) = status {
            let (rect, clip) = clipped_rect(root, panel_clip, (14, 114, 332, 22));
            if !clip.is_empty() {
                push_text(part, screen.root, &text, color, rect, clip, 0);
            }
        }
    }

    for (label, geom) in [
        ("Confirm", F4_PROTECT_CONFIRM_BTN_GEOM),
        ("Cancel", F4_PROTECT_CANCEL_BTN_GEOM),
    ] {
        let (rect, scissor) = clipped_rect(root, panel_clip, geom);
        if scissor.is_empty() {
            continue;
        }
        append_solid_box(
            part,
            screen.root,
            rect,
            [44, 52, 68, 240],
            [160, 174, 198, 255],
            scissor,
        );
        push_text(part, screen.root, label, [242, 242, 246], rect, scissor, 1);
    }
}

fn clipped_rect(root: RectI, panel_clip: RectI, geom: (i32, i32, i32, i32)) -> (RectI, RectI) {
    let rect = RectI::new(root.x + geom.0, root.y + geom.1, geom.2, geom.3);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

fn push_text(
    part: &mut DrawList,
    widget: WidgetId,
    label: &str,
    color: [u8; 3],
    rect: RectI,
    scissor: RectI,
    h_align: u8,
) {
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text: Arc::from(label),
        font: 12,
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

fn format_protection_error(err: ItemProtectionError) -> String {
    match err {
        ItemProtectionError::ItemsNotConfigured => "Item session not configured".into(),
        ItemProtectionError::RequestPending => "Request pending...".into(),
        ItemProtectionError::InvalidPasswordLength => "Password must be 3 to 8 bytes".into(),
        ItemProtectionError::PasswordMismatch => "Passwords do not match".into(),
    }
}

fn format_protection_outcome(outcome: ItemProtectionOutcome) -> (String, [u8; 3]) {
    match outcome {
        ItemProtectionOutcome::Enabled => ("Protection enabled".into(), [156, 232, 168]),
        ItemProtectionOutcome::AlreadyConfigured => {
            ("Protection already configured".into(), [255, 148, 148])
        }
        ItemProtectionOutcome::EnableRejected { result } => {
            (format!("Enable rejected ({result})"), [255, 148, 148])
        }
        ItemProtectionOutcome::Unlocked => ("Session unlocked".into(), [156, 232, 168]),
        ItemProtectionOutcome::WrongPassword {
            remaining_retries: Some(n),
        } => (
            format!("Wrong password ({n} retries left)"),
            [255, 148, 148],
        ),
        ItemProtectionOutcome::WrongPassword {
            remaining_retries: None,
        } => ("Wrong password".into(), [255, 148, 148]),
        ItemProtectionOutcome::RetryLimitExceeded => {
            ("Retry limit exceeded".into(), [255, 148, 148])
        }
        ItemProtectionOutcome::UnlockRejected { result } => {
            (format!("Unlock rejected ({result})"), [255, 148, 148])
        }
    }
}
