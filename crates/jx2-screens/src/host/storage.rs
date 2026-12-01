use std::sync::Arc;

use jx2_app::{
    StorageBoxRequest, StorageError, StoragePanelView, STORAGE_GRID_HEIGHT, STORAGE_GRID_WIDTH,
};
use jx2_item::{
    split_copper, EquipRequirements, InventoryLocation, MAX_SILVER_COPPER, ROOM_BAG, ROOM_STORAGE,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::{matrix_spec, MatrixGeometry};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd,
    WidgetFlags, WidgetId, F4_INVENTORY_HASH,
};

use crate::role_select::{
    panel_clip_rect, prepend_panel_and_edit_backgrounds, prepend_panel_background,
};

pub(crate) const STORAGE_PANEL_HASH: u32 = 0x4A58_3515;
pub(crate) const STORAGE_SILVER_MODAL_HASH: u32 = 0x4A58_3516;
pub(crate) const STORAGE_PASSWORD_MODAL_HASH: u32 = 0x4A58_3517;

pub(crate) const STORAGE_PW_INPUT: &str = "InputPassword";
pub(crate) const STORAGE_NEW_PW_INPUT: &str = "InputNewPassword";

const CELL_W: i32 = 56;
const CELL_H: i32 = 28;
const CELL_GAP: i32 = 4;
const GRID_X: i32 = 22;
const GRID_Y: i32 = 66;

const STORAGE_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=190\n\
Top=20\n\
Width=340\n\
Height=404\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=220\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=STORAGE BOX\n";

const STORAGE_SILVER_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=140\n\
Width=320\n\
Height=196\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=220\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=SILVER TRANSFER\n";

const STORAGE_PASSWORD_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=230\n\
Top=120\n\
Width=340\n\
Height=272\n\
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
$Text=STORAGE SECURITY\n\
\n\
[InputPassword]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=110\n\
Top=36\n\
Width=206\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=8\n\
$Text=\n\
\n\
[InputNewPassword]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=110\n\
Top=64\n\
Width=206\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=8\n\
$Text=\n";

/// Builds the layout document for `KUiStoreBox` (`STORAGE_PANEL_HASH`).
pub(crate) fn storage_panel_layout() -> LayoutDoc {
    parse_layout(STORAGE_PANEL_INI, STORAGE_PANEL_HASH)
}

/// Builds the layout document for the Deposit/Withdraw silver modal (`STORAGE_SILVER_MODAL_HASH`).
pub(crate) fn storage_silver_modal_layout() -> LayoutDoc {
    parse_layout(STORAGE_SILVER_MODAL_INI, STORAGE_SILVER_MODAL_HASH)
}

/// Builds the layout document for the Password/Lock modal (`STORAGE_PASSWORD_MODAL_HASH`).
pub(crate) fn storage_password_modal_layout() -> LayoutDoc {
    parse_layout(STORAGE_PASSWORD_MODAL_INI, STORAGE_PASSWORD_MODAL_HASH)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SilverModalMode {
    Deposit,
    Withdraw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingStorageDrag {
    pub item_id: u32,
    pub source: InventoryLocation,
    pub origin: PointI,
}

#[derive(Debug, Default)]
pub(crate) struct StorageUiState {
    pub prev_is_open: bool,
    pub selected_storage_item: Option<u32>,
    pub selected_bag_item: Option<u32>,
    pub pending_drag: Option<PendingStorageDrag>,
    pub silver_modal_mode: Option<SilverModalMode>,
    pub silver_draft_copper: i32,
    pub status_banner: Option<String>,
    pub modal_status_banner: Option<String>,
}

impl StorageUiState {
    pub(crate) fn clear_modals(&mut self) {
        self.silver_modal_mode = None;
        self.silver_draft_copper = 0;
        self.modal_status_banner = None;
    }

    pub(crate) fn reset_closed(&mut self) {
        self.prev_is_open = false;
        self.selected_storage_item = None;
        self.selected_bag_item = None;
        self.pending_drag = None;
        self.clear_modals();
        self.status_banner = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StorageClickOutcome {
    Consumed,
    ClosePanel,
    SelectPage(u8),
    OpenSilverModal(SilverModalMode),
    ConfirmSilverTransfer,
    CancelSilverModal,
    OpenPasswordModal,
    SubmitSetPassword,
    SubmitChangePassword,
    SubmitClearPassword,
    SubmitLock,
    SubmitUnlock,
    SubmitPrepareForceUnlock(bool),
    SubmitCompleteForceUnlock,
    CancelPasswordModal,
    StoreSelectedBagItem,
    TakeSelectedStorageItem,
}

#[derive(Debug, Clone, Copy)]
enum StorageButtonKind {
    StepSilver(i32),
    MaxSilver,
    ClearSilver,
    Outcome(StorageClickOutcome),
}

struct StorageButton {
    label: String,
    kind: StorageButtonKind,
    enabled: bool,
    rect: RectI,
    scissor: RectI,
}

pub(crate) fn format_copper(amount: i32) -> String {
    let denom = split_copper(amount);
    format!("{}g {}s {}c", denom.gold, denom.silver, denom.copper)
}

pub(crate) fn format_storage_error(err: StorageError) -> String {
    match err {
        StorageError::Disconnected => "Disconnected: cannot send storage command".to_owned(),
        StorageError::ItemsNotConfigured => "Inventory not ready for storage".to_owned(),
        StorageError::NotOpen => "Storage box is not open".to_owned(),
        StorageError::PageLocked => "Target storage page is locked".to_owned(),
        StorageError::InvalidLocation => "Invalid storage or bag slot".to_owned(),
        StorageError::InvalidMove => "Cannot move item to target slot".to_owned(),
        StorageError::InvalidSplit => "Cannot split item stack".to_owned(),
        StorageError::InvalidSilverRooms => "Invalid silver transfer rooms".to_owned(),
        StorageError::InvalidSilverAmount => "Silver amount exceeds available or cap".to_owned(),
        StorageError::InvalidPassword => "Password must be 3..=8 characters".to_owned(),
        StorageError::InvalidOpCode => "Unsupported storage operation".to_owned(),
    }
}

fn clipped_rect(root: RectI, panel_clip: RectI, x: i32, y: i32, w: i32, h: i32) -> (RectI, RectI) {
    let rect = RectI::new(root.x + x, root.y + y, w, h);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

fn push_text(
    part: &mut DrawList,
    widget: WidgetId,
    text: Arc<str>,
    color: [u8; 3],
    rect: RectI,
    scissor: RectI,
) {
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text,
        font: 12,
        color,
        border: None,
        rect,
        h_align: 0,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

fn grid_cell_rect(root: RectI, panel_clip: RectI, gx: u8, gy: u8) -> (RectI, RectI) {
    let x = GRID_X + i32::from(gx) * (CELL_W + CELL_GAP);
    let y = GRID_Y + i32::from(gy) * (CELL_H + CELL_GAP);
    clipped_rect(root, panel_clip, x, y, CELL_W, CELL_H)
}

fn push_button(
    out: &mut Vec<StorageButton>,
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
    label: &str,
    kind: StorageButtonKind,
    enabled: bool,
) {
    let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
    if !scissor.is_empty() {
        out.push(StorageButton {
            label: label.to_owned(),
            kind,
            enabled,
            rect,
            scissor,
        });
    }
}

fn storage_panel_buttons(
    root: RectI,
    panel_clip: RectI,
    view: &StoragePanelView,
    ui: &StorageUiState,
) -> Vec<StorageButton> {
    let mut out = Vec::new();
    push_button(
        &mut out,
        root,
        panel_clip,
        (300, 6, 26, 22),
        "X",
        StorageButtonKind::Outcome(StorageClickOutcome::ClosePanel),
        true,
    );

    let prev_page = view.active_page.saturating_sub(1);
    push_button(
        &mut out,
        root,
        panel_clip,
        (22, 34, 62, 22),
        "PREV",
        StorageButtonKind::Outcome(StorageClickOutcome::SelectPage(prev_page)),
        view.active_page > 0,
    );

    let next_page = view.active_page.saturating_add(1);
    push_button(
        &mut out,
        root,
        panel_clip,
        (256, 34, 62, 22),
        "NEXT",
        StorageButtonKind::Outcome(StorageClickOutcome::SelectPage(next_page)),
        next_page < view.unlocked_pages,
    );

    push_button(
        &mut out,
        root,
        panel_clip,
        (22, 336, 72, 24),
        "DEPOSIT",
        StorageButtonKind::Outcome(StorageClickOutcome::OpenSilverModal(
            SilverModalMode::Deposit,
        )),
        view.is_open,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (98, 336, 76, 24),
        "WITHDRAW",
        StorageButtonKind::Outcome(StorageClickOutcome::OpenSilverModal(
            SilverModalMode::Withdraw,
        )),
        view.is_open,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (178, 336, 74, 24),
        "PASSWORD",
        StorageButtonKind::Outcome(StorageClickOutcome::OpenPasswordModal),
        view.is_open,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (256, 336, 62, 24),
        if view.is_locked() { "UNLOCK" } else { "LOCK" },
        StorageButtonKind::Outcome(StorageClickOutcome::OpenPasswordModal),
        view.is_open,
    );

    push_button(
        &mut out,
        root,
        panel_clip,
        (22, 362, 144, 22),
        "STORE SELECTED",
        StorageButtonKind::Outcome(StorageClickOutcome::StoreSelectedBagItem),
        view.is_open && ui.selected_bag_item.is_some(),
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (174, 362, 144, 22),
        "TAKE SELECTED",
        StorageButtonKind::Outcome(StorageClickOutcome::TakeSelectedStorageItem),
        view.is_open && ui.selected_storage_item.is_some(),
    );
    out
}

fn silver_modal_buttons(
    root: RectI,
    panel_clip: RectI,
    view: &StoragePanelView,
    ui: &StorageUiState,
) -> Vec<StorageButton> {
    let mut out = Vec::new();
    let max_amount = match ui.silver_modal_mode {
        Some(SilverModalMode::Deposit) => view
            .bag_silver
            .min(MAX_SILVER_COPPER.saturating_sub(view.storage_silver)),
        Some(SilverModalMode::Withdraw) => view
            .storage_silver
            .min(MAX_SILVER_COPPER.saturating_sub(view.bag_silver)),
        None => 0,
    }
    .max(0);

    push_button(
        &mut out,
        root,
        panel_clip,
        (14, 102, 46, 22),
        "+1G",
        StorageButtonKind::StepSilver(10_000),
        max_amount > 0,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (64, 102, 46, 22),
        "+10S",
        StorageButtonKind::StepSilver(1_000),
        max_amount > 0,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (114, 102, 42, 22),
        "+1S",
        StorageButtonKind::StepSilver(100),
        max_amount > 0,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (160, 102, 42, 22),
        "+1C",
        StorageButtonKind::StepSilver(1),
        max_amount > 0,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (206, 102, 48, 22),
        "MAX",
        StorageButtonKind::MaxSilver,
        max_amount > 0,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (258, 102, 48, 22),
        "CLR",
        StorageButtonKind::ClearSilver,
        ui.silver_draft_copper > 0,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (14, 152, 138, 24),
        "CONFIRM",
        StorageButtonKind::Outcome(StorageClickOutcome::ConfirmSilverTransfer),
        ui.silver_draft_copper > 0 && ui.silver_draft_copper <= max_amount,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (168, 152, 138, 24),
        "CANCEL",
        StorageButtonKind::Outcome(StorageClickOutcome::CancelSilverModal),
        true,
    );
    out
}

fn password_modal_buttons(
    root: RectI,
    panel_clip: RectI,
    view: &StoragePanelView,
) -> Vec<StorageButton> {
    let mut out = Vec::new();
    let has_pw = view.has_password();
    let force_pending = view.is_force_unlock_pending();

    push_button(
        &mut out,
        root,
        panel_clip,
        (14, 100, 98, 24),
        "SET PW",
        StorageButtonKind::Outcome(StorageClickOutcome::SubmitSetPassword),
        !has_pw,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (120, 100, 98, 24),
        "CHANGE PW",
        StorageButtonKind::Outcome(StorageClickOutcome::SubmitChangePassword),
        has_pw,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (226, 100, 98, 24),
        "CLEAR PW",
        StorageButtonKind::Outcome(StorageClickOutcome::SubmitClearPassword),
        has_pw,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (14, 132, 148, 24),
        "LOCK BOX",
        StorageButtonKind::Outcome(StorageClickOutcome::SubmitLock),
        has_pw,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (176, 132, 148, 24),
        "UNLOCK BOX",
        StorageButtonKind::Outcome(StorageClickOutcome::SubmitUnlock),
        has_pw,
    );
    if force_pending {
        push_button(
            &mut out,
            root,
            panel_clip,
            (14, 164, 148, 24),
            "CANCEL FORCE",
            StorageButtonKind::Outcome(StorageClickOutcome::SubmitPrepareForceUnlock(false)),
            true,
        );
        push_button(
            &mut out,
            root,
            panel_clip,
            (176, 164, 148, 24),
            "DO FORCE",
            StorageButtonKind::Outcome(StorageClickOutcome::SubmitCompleteForceUnlock),
            true,
        );
    } else {
        push_button(
            &mut out,
            root,
            panel_clip,
            (14, 164, 148, 24),
            "PREP FORCE",
            StorageButtonKind::Outcome(StorageClickOutcome::SubmitPrepareForceUnlock(true)),
            has_pw,
        );
    }
    push_button(
        &mut out,
        root,
        panel_clip,
        (14, 232, 310, 24),
        "CLOSE",
        StorageButtonKind::Outcome(StorageClickOutcome::CancelPasswordModal),
        true,
    );
    out
}

fn draw_button_list(part: &mut DrawList, widget: WidgetId, buttons: &[StorageButton]) {
    for btn in buttons {
        let (bg, border, fg) = if btn.enabled {
            ([44, 52, 68, 240], [160, 174, 198, 255], [242, 242, 246])
        } else {
            ([30, 32, 38, 220], [84, 88, 98, 220], [128, 132, 140])
        };
        append_solid_box(part, widget, btn.rect, bg, border, btn.scissor);
        let label_rect = RectI::new(
            btn.rect.x + 6,
            btn.rect.y,
            (btn.rect.width - 12).max(1),
            btn.rect.height,
        );
        push_text(
            part,
            widget,
            Arc::from(btn.label.as_str()),
            fg,
            label_rect,
            btn.scissor,
        );
    }
}

pub(crate) fn draw_storage_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &StoragePanelView,
    ui: &StorageUiState,
) {
    let Some((root, panel_clip)) = prepend_panel_background(
        screen,
        part,
        viewport,
        [18, 22, 32, 255],
        [104, 118, 142, 255],
    ) else {
        return;
    };

    let (page_rect, page_clip) = clipped_rect(root, panel_clip, 90, 34, 160, 22);
    if !page_clip.is_empty() {
        let lock_tag = if view.is_locked() {
            "LOCKED"
        } else if view.is_force_unlock_pending() {
            "FORCE"
        } else if view.has_password() {
            "PW"
        } else {
            "OPEN"
        };
        let label = format!(
            "Page {}/{} ({lock_tag})",
            view.active_page + 1,
            view.unlocked_pages
        );
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [236, 220, 152],
            page_rect,
            page_clip,
        );
    }

    for gy in 0..STORAGE_GRID_HEIGHT {
        for gx in 0..STORAGE_GRID_WIDTH {
            let (rect, scissor) = grid_cell_rect(root, panel_clip, gx, gy);
            if scissor.is_empty() {
                continue;
            }
            let entry = view
                .page_items
                .iter()
                .find(|entry| entry.x == gx && entry.page_y == gy);
            let is_selected = entry
                .is_some_and(|item_entry| ui.selected_storage_item == Some(item_entry.item.id));
            let (bg, border) = match (entry.is_some(), is_selected) {
                (true, true) => ([68, 86, 128, 240], [255, 220, 120, 255]),
                (true, false) => ([42, 56, 78, 232], [136, 164, 202, 255]),
                (false, _) => ([24, 28, 36, 210], [72, 80, 96, 220]),
            };
            append_solid_box(part, screen.root, rect, bg, border, scissor);
            if let Some(entry) = entry {
                let label = format!("#{}", entry.item.id);
                let text_rect = RectI::new(
                    rect.x + 3,
                    rect.y + 1,
                    (rect.width - 6).max(1),
                    rect.height - 2,
                );
                push_text(
                    part,
                    screen.root,
                    Arc::from(label.as_str()),
                    [236, 240, 248],
                    text_rect,
                    scissor,
                );
            }
        }
    }

    let (storage_bal_rect, storage_bal_clip) = clipped_rect(root, panel_clip, 22, 294, 296, 18);
    if !storage_bal_clip.is_empty() {
        let text = format!("Storage: {}", format_copper(view.storage_silver));
        push_text(
            part,
            screen.root,
            Arc::from(text.as_str()),
            [248, 216, 124],
            storage_bal_rect,
            storage_bal_clip,
        );
    }
    let (bag_bal_rect, bag_bal_clip) = clipped_rect(root, panel_clip, 22, 314, 296, 18);
    if !bag_bal_clip.is_empty() {
        let text = format!("Bag: {}", format_copper(view.bag_silver));
        push_text(
            part,
            screen.root,
            Arc::from(text.as_str()),
            [208, 220, 236],
            bag_bal_rect,
            bag_bal_clip,
        );
    }

    let buttons = storage_panel_buttons(root, panel_clip, view, ui);
    draw_button_list(part, screen.root, &buttons);

    let status_text = ui
        .status_banner
        .as_deref()
        .or_else(|| view.last_feedback.as_ref().map(|fb| fb.text.as_str()));
    if let Some(text) = status_text {
        let (rect, scissor) = clipped_rect(root, panel_clip, 22, 385, 296, 18);
        if !scissor.is_empty() {
            let color = if ui.status_banner.is_some()
                || view.last_feedback.as_ref().is_some_and(|fb| !fb.succeeded)
            {
                [255, 148, 148]
            } else {
                [172, 236, 172]
            };
            push_text(part, screen.root, Arc::from(text), color, rect, scissor);
        }
    }
}

pub(crate) fn draw_silver_modal_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &StoragePanelView,
    ui: &StorageUiState,
) {
    let Some((root, panel_clip)) = prepend_panel_background(
        screen,
        part,
        viewport,
        [20, 24, 36, 255],
        [136, 154, 184, 255],
    ) else {
        return;
    };
    let mode_label = match ui.silver_modal_mode {
        Some(SilverModalMode::Withdraw) => "MODE: WITHDRAW (Storage -> Bag)",
        _ => "MODE: DEPOSIT (Bag -> Storage)",
    };
    let (mode_rect, mode_clip) = clipped_rect(root, panel_clip, 14, 34, 292, 18);
    if !mode_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from(mode_label),
            [220, 232, 248],
            mode_rect,
            mode_clip,
        );
    }

    let (bal_rect, bal_clip) = clipped_rect(root, panel_clip, 14, 56, 292, 18);
    if !bal_clip.is_empty() {
        let bal_text = format!(
            "Bag: {} | Store: {}",
            format_copper(view.bag_silver),
            format_copper(view.storage_silver)
        );
        push_text(
            part,
            screen.root,
            Arc::from(bal_text.as_str()),
            [200, 208, 224],
            bal_rect,
            bal_clip,
        );
    }

    let (amt_rect, amt_clip) = clipped_rect(root, panel_clip, 14, 78, 292, 18);
    if !amt_clip.is_empty() {
        let amt_text = format!("Amount: {}", format_copper(ui.silver_draft_copper));
        push_text(
            part,
            screen.root,
            Arc::from(amt_text.as_str()),
            [255, 220, 120],
            amt_rect,
            amt_clip,
        );
    }

    let buttons = silver_modal_buttons(root, panel_clip, view, ui);
    draw_button_list(part, screen.root, &buttons);

    if let Some(err) = ui.modal_status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root, panel_clip, 14, 130, 292, 18);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(err),
                [255, 148, 148],
                rect,
                scissor,
            );
        }
    }
}

pub(crate) fn draw_password_modal_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &StoragePanelView,
    ui: &StorageUiState,
) {
    let Some((root, panel_clip)) = prepend_panel_and_edit_backgrounds(
        screen,
        part,
        viewport,
        [20, 24, 36, 255],
        [136, 154, 184, 255],
        &[STORAGE_PW_INPUT, STORAGE_NEW_PW_INPUT],
    ) else {
        return;
    };
    let (pw_lbl_rect, pw_lbl_clip) = clipped_rect(root, panel_clip, 14, 38, 92, 18);
    if !pw_lbl_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("Password:"),
            [220, 228, 240],
            pw_lbl_rect,
            pw_lbl_clip,
        );
    }
    let (npw_lbl_rect, npw_lbl_clip) = clipped_rect(root, panel_clip, 14, 66, 92, 18);
    if !npw_lbl_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("New PW:"),
            [220, 228, 240],
            npw_lbl_rect,
            npw_lbl_clip,
        );
    }

    let buttons = password_modal_buttons(root, panel_clip, view);
    draw_button_list(part, screen.root, &buttons);

    let msg = ui
        .modal_status_banner
        .as_deref()
        .or_else(|| view.last_feedback.as_ref().map(|fb| fb.text.as_str()));
    if let Some(text) = msg {
        let (rect, scissor) = clipped_rect(root, panel_clip, 14, 198, 312, 24);
        if !scissor.is_empty() {
            let color = if ui.modal_status_banner.is_some()
                || view.last_feedback.as_ref().is_some_and(|fb| !fb.succeeded)
            {
                [255, 148, 148]
            } else {
                [172, 236, 172]
            };
            push_text(part, screen.root, Arc::from(text), color, rect, scissor);
        }
    }
}

fn topmost_screen_with_hash(shell: &DawnUiShell, cursor: PointI, hash: u32) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return (screen.hash == hash).then_some(screen);
        }
    }
    None
}

pub(crate) fn f4_bag_cell_at(shell: &DawnUiShell, cursor: PointI) -> Option<(u8, u8)> {
    let f4 = topmost_screen_with_hash(shell, cursor, F4_INVENTORY_HASH)?;
    let grid_id = f4.tree.find("ItemGrid")?;
    let grid = f4.tree.widget(grid_id)?;
    if grid.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let spec = matrix_spec(grid)?;
    let geometry = MatrixGeometry::new(grid.absolute, &spec)?;
    for y in 0..spec.v_units {
        for x in 0..spec.h_units {
            if let Some(rect) = geometry.slot_rect(x, y) {
                if rect.intersect(&grid.clip).contains(cursor) {
                    return Some((x as u8, y as u8));
                }
            }
        }
    }
    None
}

pub(crate) fn storage_cell_at(shell: &DawnUiShell, cursor: PointI) -> Option<(u8, u8)> {
    let screen = topmost_screen_with_hash(shell, cursor, STORAGE_PANEL_HASH)?;
    let (root, panel_clip) = panel_clip_rect(screen, shell.viewport())?;
    for gy in 0..STORAGE_GRID_HEIGHT {
        for gx in 0..STORAGE_GRID_WIDTH {
            let (_rect, scissor) = grid_cell_rect(root, panel_clip, gx, gy);
            if !scissor.is_empty() && scissor.contains(cursor) {
                return Some((gx, gy));
            }
        }
    }
    None
}

pub(crate) fn handle_storage_click(
    shell: &DawnUiShell,
    view: &StoragePanelView,
    cursor: PointI,
    ui: &mut StorageUiState,
) -> Option<StorageClickOutcome> {
    let viewport = shell.viewport();
    if let Some(modal) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == STORAGE_SILVER_MODAL_HASH)
    {
        if shell.accepts_input(modal.id) {
            let (root, panel_clip) = panel_clip_rect(modal, viewport)?;
            if !panel_clip.contains(cursor) {
                return None;
            }
            let max_amount = match ui.silver_modal_mode {
                Some(SilverModalMode::Deposit) => view
                    .bag_silver
                    .min(MAX_SILVER_COPPER.saturating_sub(view.storage_silver)),
                Some(SilverModalMode::Withdraw) => view
                    .storage_silver
                    .min(MAX_SILVER_COPPER.saturating_sub(view.bag_silver)),
                None => 0,
            }
            .max(0);
            for btn in silver_modal_buttons(root, panel_clip, view, ui) {
                if btn.scissor.contains(cursor) {
                    if !btn.enabled {
                        return Some(StorageClickOutcome::Consumed);
                    }
                    match btn.kind {
                        StorageButtonKind::StepSilver(delta) => {
                            ui.silver_draft_copper = ui
                                .silver_draft_copper
                                .saturating_add(delta)
                                .clamp(0, max_amount);
                            ui.modal_status_banner = None;
                            return Some(StorageClickOutcome::Consumed);
                        }
                        StorageButtonKind::MaxSilver => {
                            ui.silver_draft_copper = max_amount;
                            ui.modal_status_banner = None;
                            return Some(StorageClickOutcome::Consumed);
                        }
                        StorageButtonKind::ClearSilver => {
                            ui.silver_draft_copper = 0;
                            ui.modal_status_banner = None;
                            return Some(StorageClickOutcome::Consumed);
                        }
                        StorageButtonKind::Outcome(outcome) => return Some(outcome),
                    }
                }
            }
            return Some(StorageClickOutcome::Consumed);
        }
    }

    if let Some(modal) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == STORAGE_PASSWORD_MODAL_HASH)
    {
        if shell.accepts_input(modal.id) {
            let (root, panel_clip) = panel_clip_rect(modal, viewport)?;
            if !panel_clip.contains(cursor) {
                return None;
            }
            for btn in password_modal_buttons(root, panel_clip, view) {
                if btn.scissor.contains(cursor) {
                    if !btn.enabled {
                        return Some(StorageClickOutcome::Consumed);
                    }
                    if let StorageButtonKind::Outcome(outcome) = btn.kind {
                        return Some(outcome);
                    }
                }
            }
            return Some(StorageClickOutcome::Consumed);
        }
    }

    let screen = topmost_screen_with_hash(shell, cursor, STORAGE_PANEL_HASH)?;
    let (root, panel_clip) = panel_clip_rect(screen, viewport)?;
    if !panel_clip.contains(cursor) {
        return None;
    }

    for btn in storage_panel_buttons(root, panel_clip, view, ui) {
        if btn.scissor.contains(cursor) {
            if !btn.enabled {
                return Some(StorageClickOutcome::Consumed);
            }
            if let StorageButtonKind::Outcome(outcome) = btn.kind {
                return Some(outcome);
            }
        }
    }

    if let Some((gx, gy)) = storage_cell_at(shell, cursor) {
        let found = view
            .page_items
            .iter()
            .find(|entry| entry.x == gx && entry.page_y == gy);
        ui.selected_storage_item = found.map(|entry| entry.item.id);
        return Some(StorageClickOutcome::Consumed);
    }

    Some(StorageClickOutcome::Consumed)
}

pub(crate) fn read_password_modal_inputs(shell: &DawnUiShell) -> (String, String) {
    let Some(modal) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == STORAGE_PASSWORD_MODAL_HASH)
    else {
        return (String::new(), String::new());
    };
    let pw = modal
        .tree
        .find(STORAGE_PW_INPUT)
        .map(|id| modal.edit_value(id))
        .unwrap_or_default();
    let new_pw = modal
        .tree
        .find(STORAGE_NEW_PW_INPUT)
        .map(|id| modal.edit_value(id))
        .unwrap_or_default();
    (pw, new_pw)
}

pub(crate) fn clear_password_modal_inputs(shell: &mut DawnUiShell) {
    if let Some(modal) = shell
        .screens_mut()
        .iter_mut()
        .rev()
        .find(|s| s.hash == STORAGE_PASSWORD_MODAL_HASH)
    {
        if let Some(id) = modal.tree.find(STORAGE_PW_INPUT) {
            modal.clear_edit(id);
        }
        if let Some(id) = modal.tree.find(STORAGE_NEW_PW_INPUT) {
            modal.clear_edit(id);
        }
    }
}

pub(crate) fn validate_password_len(password: &str) -> Result<(), StorageError> {
    if (3..=8).contains(&password.len()) {
        Ok(())
    } else {
        Err(StorageError::InvalidPassword)
    }
}

pub(crate) fn execute_password_request(
    session: &mut jx2_app::GameSession,
    request: StorageBoxRequest<'_>,
) -> Result<(), StorageError> {
    session.storage_box_operation(request).map(|_| ())
}

pub(crate) fn move_bag_item_to_storage_page(
    session: &mut jx2_app::GameSession,
    item_id: u32,
) -> Result<(), StorageError> {
    let view = session.storage_panel_view();
    let inv = session
        .inventory()
        .ok_or(StorageError::ItemsNotConfigured)?;
    let storage_room = inv
        .room_view(ROOM_STORAGE)
        .ok_or(StorageError::ItemsNotConfigured)?;
    let page_y_start = view.active_page * STORAGE_GRID_HEIGHT;
    for y_ui in 0..STORAGE_GRID_HEIGHT {
        let y_room = page_y_start + y_ui;
        for x_ui in 0..STORAGE_GRID_WIDTH {
            let idx = usize::from(y_room) * usize::from(storage_room.width) + usize::from(x_ui);
            if storage_room.cells.get(idx).is_some_and(Option::is_none) {
                return session.storage_move_item(
                    item_id,
                    InventoryLocation {
                        room: ROOM_STORAGE,
                        x: x_ui,
                        y: y_room,
                    },
                    EquipRequirements::Unknown,
                );
            }
        }
    }
    Err(StorageError::InvalidMove)
}

pub(crate) fn move_storage_item_to_bag(
    session: &mut jx2_app::GameSession,
    item_id: u32,
) -> Result<(), StorageError> {
    let inv = session
        .inventory()
        .ok_or(StorageError::ItemsNotConfigured)?;
    let bag_room = inv
        .room_view(ROOM_BAG)
        .ok_or(StorageError::ItemsNotConfigured)?;
    for y in 0..bag_room.height {
        for x in 0..bag_room.width {
            let idx = usize::from(y) * usize::from(bag_room.width) + usize::from(x);
            if bag_room.cells.get(idx).is_some_and(Option::is_none) {
                return session.storage_move_item(
                    item_id,
                    InventoryLocation {
                        room: ROOM_BAG,
                        x,
                        y,
                    },
                    EquipRequirements::Unknown,
                );
            }
        }
    }
    Err(StorageError::InvalidMove)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{item_screen_layouts, LayoutLoader};

    const OVERLAY_HASH: u32 = 0x4A58_9911;

    fn test_shell_with_overlay() -> DawnUiShell {
        let [_, f4] = item_screen_layouts(&[]);
        let overlay = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=600\nHeight=500\n",
            OVERLAY_HASH,
        );
        DawnUiShell::new(
            LayoutLoader::from_docs(vec![f4, storage_panel_layout(), overlay]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        )
    }

    #[test]
    fn f4_and_storage_cell_hit_testing_rejects_occluding_topmost_screen() {
        let mut shell = test_shell_with_overlay();
        assert!(shell.open(F4_INVENTORY_HASH));
        assert!(shell.open(STORAGE_PANEL_HASH));

        let f4_cell_0_0 = PointI::new(47, 89);
        let screen = shell.screens().last().unwrap();
        let (root, clip) = panel_clip_rect(screen, shell.viewport()).unwrap();
        let storage_cell_0_0 = grid_cell_rect(root, clip, 0, 0).0.center();
        assert_eq!(f4_bag_cell_at(&shell, f4_cell_0_0), Some((0, 0)));
        assert_eq!(storage_cell_at(&shell, storage_cell_0_0), Some((0, 0)));

        // Open an overlapping window on top of both F4 and Storage.
        assert!(shell.open(OVERLAY_HASH));
        assert_eq!(f4_bag_cell_at(&shell, f4_cell_0_0), None);
        assert_eq!(storage_cell_at(&shell, storage_cell_0_0), None);
    }
}
