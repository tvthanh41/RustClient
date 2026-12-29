use std::sync::Arc;

use jx2_app::{GameSession, ItemProtectionError, ItemProtectionOutcome, ItemProtectionRequest};
use jx2_protocol::{encode_item_lock_password_slot, C2sItemLockOp};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd,
    WidgetFlags, WidgetId,
};

use super::ui_helpers::clipped_rect;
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
    let (_, confirm_clip) = clipped_rect(
        root,
        panel_clip,
        F4_PROTECT_CONFIRM_BTN_GEOM.0,
        F4_PROTECT_CONFIRM_BTN_GEOM.1,
        F4_PROTECT_CONFIRM_BTN_GEOM.2,
        F4_PROTECT_CONFIRM_BTN_GEOM.3,
    );
    if !confirm_clip.is_empty() && confirm_clip.contains(cursor) {
        return Some(F4ProtectionModalOutcome::Confirm);
    }
    let (_, cancel_clip) = clipped_rect(
        root,
        panel_clip,
        F4_PROTECT_CANCEL_BTN_GEOM.0,
        F4_PROTECT_CANCEL_BTN_GEOM.1,
        F4_PROTECT_CANCEL_BTN_GEOM.2,
        F4_PROTECT_CANCEL_BTN_GEOM.3,
    );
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
    let (sub_rect, sub_clip) = clipped_rect(root, panel_clip, 14, 30, 332, 18);
    if !sub_clip.is_empty() {
        push_aligned_text(
            part,
            screen.root,
            subtitle,
            [212, 224, 242],
            sub_rect,
            sub_clip,
            0,
        );
    }

    let (pw_rect, pw_clip) = clipped_rect(root, panel_clip, 14, 54, 92, 20);
    if !pw_clip.is_empty() {
        push_aligned_text(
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
        let (cfg_rect, cfg_clip) = clipped_rect(root, panel_clip, 14, 82, 92, 20);
        if !cfg_clip.is_empty() {
            push_aligned_text(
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
            let (rect, clip) = clipped_rect(root, panel_clip, 14, 114, 332, 22);
            if !clip.is_empty() {
                push_aligned_text(part, screen.root, &text, color, rect, clip, 0);
            }
        }
    }

    for (label, geom) in [
        ("Confirm", F4_PROTECT_CONFIRM_BTN_GEOM),
        ("Cancel", F4_PROTECT_CANCEL_BTN_GEOM),
    ] {
        let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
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
        push_aligned_text(part, screen.root, label, [242, 242, 246], rect, scissor, 1);
    }
}

fn push_aligned_text(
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

// TODO(FEAT-14-15-02): defer BtnLock cursor-click (0x0 rect), BtnViewLockItem, and C2S 0x54 ops 0x0d/0x0e (U-2).
pub(crate) const F4_LOCK_OP_EXT_MODAL_HASH: u32 = 0x4A58_3527;
pub(crate) const F4_LOCK_OP_OLD_PW_INPUT: &str = "InputOldProtectPassword";

const F4_LOCK_OP_EXT_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=230\n\
Top=130\n\
Width=360\n\
Height=224\n\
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
$Text=ITEM LOCK OPERATION\n\
\n\
[InputOldProtectPassword]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=110\n\
Top=42\n\
Width=226\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
Password=1\n\
MaxLen=8\n\
$Text=\n\
\n\
[InputProtectPassword]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=110\n\
Top=70\n\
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
Top=98\n\
Width=226\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
Password=1\n\
MaxLen=8\n\
$Text=\n\
\n\
[BtnOK]\n\
._WndType=WndButton\n\
._Parent=Main\n\
Left=14\n\
Top=176\n\
Width=158\n\
Height=26\n\
\n\
[BtnCancel]\n\
._WndType=WndButton\n\
._Parent=Main\n\
Left=188\n\
Top=176\n\
Width=158\n\
Height=26\n";

const F4_LOCK_OP_OK_BTN_GEOM: (i32, i32, i32, i32) = (14, 176, 158, 26);
const F4_LOCK_OP_CANCEL_BTN_GEOM: (i32, i32, i32, i32) = (188, 176, 158, 26);
pub(crate) fn lock_op_ext_modal_edit_ids(shell: &DawnUiShell) -> [Option<WidgetId>; 3] {
    let Some(m) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_LOCK_OP_EXT_MODAL_HASH)
    else {
        return [None; 3];
    };
    [
        m.tree.find(F4_LOCK_OP_OLD_PW_INPUT),
        m.tree.find(F4_PROTECT_PW_INPUT),
        m.tree.find(F4_PROTECT_CONFIRM_INPUT),
    ]
}

pub(crate) fn has_active_lock_op_ext_preedit(shell: &DawnUiShell) -> bool {
    shell
        .screens()
        .last()
        .filter(|s| s.hash == F4_LOCK_OP_EXT_MODAL_HASH)
        .is_some_and(|m| m.edits().focused().is_some() && m.edits().has_active_preedit())
}

pub(crate) fn close_item_lock_op_modal(
    shell: &mut DawnUiShell,
    ui: &mut ItemLockOpModalState,
) -> bool {
    if let Some(m) = shell
        .screens_mut()
        .iter_mut()
        .rev()
        .find(|s| s.hash == F4_LOCK_OP_EXT_MODAL_HASH)
    {
        for name in [
            F4_LOCK_OP_OLD_PW_INPUT,
            F4_PROTECT_PW_INPUT,
            F4_PROTECT_CONFIRM_INPUT,
        ] {
            if let Some(id) = m.tree.find(name) {
                m.clear_edit(id);
            }
        }
    }
    ui.action = None;
    ui.local_error = None;
    shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_LOCK_OP_EXT_MODAL_HASH)
        .map(|s| s.id)
        .is_some_and(|id| shell.close(id).is_some())
}

pub(crate) fn handle_item_lock_op_modal_click(
    shell: &DawnUiShell,
    cursor: PointI,
) -> Option<F4ProtectionModalOutcome> {
    let m = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_LOCK_OP_EXT_MODAL_HASH)?;
    if !shell.accepts_input(m.id) {
        return None;
    }
    let (root, clip) = panel_clip_rect(m, shell.viewport())?;
    if !clip.contains(cursor) {
        return None;
    }
    let (_, ok) = clipped_rect(
        root,
        clip,
        F4_LOCK_OP_OK_BTN_GEOM.0,
        F4_LOCK_OP_OK_BTN_GEOM.1,
        F4_LOCK_OP_OK_BTN_GEOM.2,
        F4_LOCK_OP_OK_BTN_GEOM.3,
    );
    if !ok.is_empty() && ok.contains(cursor) {
        return Some(F4ProtectionModalOutcome::Confirm);
    }
    let (_, cancel) = clipped_rect(
        root,
        clip,
        F4_LOCK_OP_CANCEL_BTN_GEOM.0,
        F4_LOCK_OP_CANCEL_BTN_GEOM.1,
        F4_LOCK_OP_CANCEL_BTN_GEOM.2,
        F4_LOCK_OP_CANCEL_BTN_GEOM.3,
    );
    if !cancel.is_empty() && cancel.contains(cursor) {
        return Some(F4ProtectionModalOutcome::Cancel);
    }
    Some(F4ProtectionModalOutcome::Consumed)
}

pub(crate) fn draw_item_lock_op_modal(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    ui: &ItemLockOpModalState,
) {
    let Some((root, panel_clip)) = prepend_panel_and_edit_backgrounds(
        screen,
        part,
        viewport,
        [20, 24, 36, 255],
        [136, 154, 184, 255],
        &[
            F4_LOCK_OP_OLD_PW_INPUT,
            F4_PROTECT_PW_INPUT,
            F4_PROTECT_CONFIRM_INPUT,
        ],
    ) else {
        return;
    };
    let Some(action) = ui.action else {
        return;
    };
    let subtitle = match action {
        ItemLockOpAction::ChangePassword => "Change protection password",
        ItemLockOpAction::StartForceUnlock => "Start force unlock?",
        ItemLockOpAction::CancelForceUnlock => "Cancel force unlock?",
        ItemLockOpAction::ConfirmPerItemUnlock => "Confirm item unlock",
    };
    let mut label = |text: &str, geom: (i32, i32, i32, i32), color| {
        let (rect, clip) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
        if !clip.is_empty() {
            push_aligned_text(part, screen.root, text, color, rect, clip, 0);
        }
    };
    label(subtitle, (14, 26, 332, 16), [212, 224, 242]);
    let normal = [220, 228, 240];
    if action == ItemLockOpAction::ChangePassword {
        for (text, y) in [("Old:", 42), ("New:", 70), ("Confirm:", 98)] {
            label(text, (14, y, 92, 20), normal);
        }
    } else if action == ItemLockOpAction::ConfirmPerItemUnlock {
        label("Password:", (14, 70, 92, 20), normal);
    }
    if let Some(err) = ui.local_error.as_deref() {
        label(err, (14, 134, 332, 22), [255, 148, 148]);
    }
    for (label, geom) in [
        ("OK", F4_LOCK_OP_OK_BTN_GEOM),
        ("Cancel", F4_LOCK_OP_CANCEL_BTN_GEOM),
    ] {
        let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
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
        push_aligned_text(part, screen.root, label, [242, 242, 246], rect, scissor, 1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemLockOpAction {
    ChangePassword,
    StartForceUnlock,
    CancelForceUnlock,
    ConfirmPerItemUnlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemLockOpRequest<'a> {
    ChangePassword {
        old_password: &'a str,
        new_password: &'a str,
        confirm_password: &'a str,
    },
    StartForceUnlock,
    CancelForceUnlock,
    ConfirmPerItemUnlock {
        password: &'a str,
    },
}

pub(crate) fn f4_lock_op_ext_modal_layout() -> LayoutDoc {
    parse_layout(F4_LOCK_OP_EXT_MODAL_INI, F4_LOCK_OP_EXT_MODAL_HASH)
}

pub(crate) fn build_item_lock_op_packet(
    req: ItemLockOpRequest<'_>,
) -> Result<C2sItemLockOp, ItemProtectionError> {
    match req {
        ItemLockOpRequest::ChangePassword {
            old_password,
            new_password,
            confirm_password,
        } => {
            if new_password != confirm_password {
                return Err(ItemProtectionError::PasswordMismatch);
            }
            let slot_a = encode_item_lock_password_slot(old_password)
                .map_err(|_| ItemProtectionError::InvalidPasswordLength)?;
            let slot_b = encode_item_lock_password_slot(new_password)
                .map_err(|_| ItemProtectionError::InvalidPasswordLength)?;
            Ok(
                C2sItemLockOp::new(C2sItemLockOp::OP_CHANGE_PASSWORD, slot_a, slot_b)
                    .expect("OP_CHANGE_PASSWORD <= MAX_OPERATION"),
            )
        }
        ItemLockOpRequest::StartForceUnlock => {
            Ok(
                C2sItemLockOp::new(C2sItemLockOp::OP_FORCE_UNLOCK_START, [0u8; 64], [0u8; 64])
                    .expect("OP_FORCE_UNLOCK_START <= MAX_OPERATION"),
            )
        }
        ItemLockOpRequest::CancelForceUnlock => {
            Ok(
                C2sItemLockOp::new(C2sItemLockOp::OP_FORCE_UNLOCK_CANCEL, [0u8; 64], [0u8; 64])
                    .expect("OP_FORCE_UNLOCK_CANCEL <= MAX_OPERATION"),
            )
        }
        ItemLockOpRequest::ConfirmPerItemUnlock { password } => {
            let slot_a = encode_item_lock_password_slot(password)
                .map_err(|_| ItemProtectionError::InvalidPasswordLength)?;
            Ok(
                C2sItemLockOp::new(C2sItemLockOp::OP_CONFIRM_ITEM_UNLOCK, slot_a, [0u8; 64])
                    .expect("OP_CONFIRM_ITEM_UNLOCK <= MAX_OPERATION"),
            )
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct ItemLockOpModalState {
    pub action: Option<ItemLockOpAction>,
    pub local_error: Option<String>,
}

pub(crate) fn open_item_lock_op_modal(
    shell: &mut DawnUiShell,
    ui: &mut ItemLockOpModalState,
    action: ItemLockOpAction,
    now_ms: u32,
) -> bool {
    if !shell.open_modal(F4_LOCK_OP_EXT_MODAL_HASH) {
        return false;
    }
    ui.action = Some(action);
    ui.local_error = None;
    if let Some(modal) = shell
        .screens_mut()
        .iter_mut()
        .rev()
        .find(|s| s.hash == F4_LOCK_OP_EXT_MODAL_HASH)
    {
        for (name, visible) in [
            (
                F4_LOCK_OP_OLD_PW_INPUT,
                action == ItemLockOpAction::ChangePassword,
            ),
            (
                F4_PROTECT_PW_INPUT,
                matches!(
                    action,
                    ItemLockOpAction::ChangePassword | ItemLockOpAction::ConfirmPerItemUnlock
                ),
            ),
            (
                F4_PROTECT_CONFIRM_INPUT,
                action == ItemLockOpAction::ChangePassword,
            ),
        ] {
            if let Some(id) = modal.tree.find(name) {
                modal.clear_edit(id);
                if let Some(w) = modal.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, !visible);
                }
            }
        }
        let focus_target = if action == ItemLockOpAction::ChangePassword {
            F4_LOCK_OP_OLD_PW_INPUT
        } else {
            F4_PROTECT_PW_INPUT
        };
        if matches!(
            action,
            ItemLockOpAction::ChangePassword | ItemLockOpAction::ConfirmPerItemUnlock
        ) {
            if let Some(id) = modal.tree.find(focus_target) {
                let _ = modal.focus_edit(id, now_ms);
            }
        }
    }
    true
}

pub(crate) fn submit_item_lock_op_modal(
    shell: &DawnUiShell,
    ui: &mut ItemLockOpModalState,
) -> Option<C2sItemLockOp> {
    let action = ui.action?;
    let modal = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_LOCK_OP_EXT_MODAL_HASH)?;
    let read_edit = |name: &str| -> String {
        modal
            .tree
            .find(name)
            .map(|id| modal.edit_value(id))
            .unwrap_or_default()
    };
    let old_pw = read_edit(F4_LOCK_OP_OLD_PW_INPUT);
    let pw = read_edit(F4_PROTECT_PW_INPUT);
    let confirm = read_edit(F4_PROTECT_CONFIRM_INPUT);
    let req = match action {
        ItemLockOpAction::ChangePassword => ItemLockOpRequest::ChangePassword {
            old_password: &old_pw,
            new_password: &pw,
            confirm_password: &confirm,
        },
        ItemLockOpAction::StartForceUnlock => ItemLockOpRequest::StartForceUnlock,
        ItemLockOpAction::CancelForceUnlock => ItemLockOpRequest::CancelForceUnlock,
        ItemLockOpAction::ConfirmPerItemUnlock => {
            ItemLockOpRequest::ConfirmPerItemUnlock { password: &pw }
        }
    };
    match build_item_lock_op_packet(req) {
        Ok(pkt) => {
            ui.local_error = None;
            Some(pkt)
        }
        Err(err) => {
            ui.local_error = Some(format_protection_error(err));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_protocol::box_password_md5_hex;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;

    #[test]
    fn item_lock_op_helpers_build_0x02_0x03_0x04_0x0b_packets() {
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![f4_lock_op_ext_modal_layout()]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut ui = ItemLockOpModalState::default();

        assert!(open_item_lock_op_modal(
            &mut shell,
            &mut ui,
            ItemLockOpAction::ChangePassword,
            0
        ));
        {
            let modal = shell.screens_mut().last_mut().unwrap();
            let old_id = modal.tree.find(F4_LOCK_OP_OLD_PW_INPUT).unwrap();
            let new_id = modal.tree.find(F4_PROTECT_PW_INPUT).unwrap();
            let cfg_id = modal.tree.find(F4_PROTECT_CONFIRM_INPUT).unwrap();
            modal.set_edit_text(old_id, "old1");
            modal.set_edit_text(new_id, "new2");
            modal.set_edit_text(cfg_id, "mismatch");
        }
        assert!(submit_item_lock_op_modal(&shell, &mut ui).is_none());
        assert_eq!(ui.local_error.as_deref(), Some("Passwords do not match"));

        {
            let modal = shell.screens_mut().last_mut().unwrap();
            let cfg_id = modal.tree.find(F4_PROTECT_CONFIRM_INPUT).unwrap();
            modal.set_edit_text(cfg_id, "new2");
        }
        let change_pkt = submit_item_lock_op_modal(&shell, &mut ui).expect("change password");
        assert_eq!(change_pkt.operation, C2sItemLockOp::OP_CHANGE_PASSWORD);
        assert_eq!(
            &change_pkt.field_a[..32],
            box_password_md5_hex("old1").as_bytes()
        );
        assert_eq!(
            &change_pkt.field_b[..32],
            box_password_md5_hex("new2").as_bytes()
        );

        assert!(open_item_lock_op_modal(
            &mut shell,
            &mut ui,
            ItemLockOpAction::StartForceUnlock,
            1
        ));
        let start_pkt = submit_item_lock_op_modal(&shell, &mut ui).expect("start force unlock");
        assert_eq!(start_pkt.operation, C2sItemLockOp::OP_FORCE_UNLOCK_START);

        assert!(open_item_lock_op_modal(
            &mut shell,
            &mut ui,
            ItemLockOpAction::CancelForceUnlock,
            2
        ));
        let cancel_pkt = submit_item_lock_op_modal(&shell, &mut ui).expect("cancel force unlock");
        assert_eq!(cancel_pkt.operation, C2sItemLockOp::OP_FORCE_UNLOCK_CANCEL);

        assert!(open_item_lock_op_modal(
            &mut shell,
            &mut ui,
            ItemLockOpAction::ConfirmPerItemUnlock,
            3
        ));
        {
            let modal = shell.screens_mut().last_mut().unwrap();
            let pw_id = modal.tree.find(F4_PROTECT_PW_INPUT).unwrap();
            modal.set_edit_text(pw_id, "pw123");
        }
        let confirm_pkt = submit_item_lock_op_modal(&shell, &mut ui).expect("confirm item unlock");
        assert_eq!(confirm_pkt.operation, C2sItemLockOp::OP_CONFIRM_ITEM_UNLOCK);
        assert_eq!(
            &confirm_pkt.field_a[..32],
            box_password_md5_hex("pw123").as_bytes()
        );
    }
}
