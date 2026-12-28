use std::sync::Arc;

use crate::host::trade::{
    ensure_button_idle_frame, legacy_grid_cell_at, legacy_grid_cell_rect,
    parse_gold_silver_coin_edits, resolve_item_icon_sprite, set_text_prop, set_widget_edit,
    set_widget_enabled, set_widget_visible, widget_hit,
};
use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use jx2_app::{
    StorageBoxRequest, StorageError, StoragePanelView, StoreBoxFlags, STORAGE_GRID_HEIGHT,
    STORAGE_GRID_WIDTH,
};
use jx2_item::{
    split_copper, EquipRequirements, InventoryLocation, ItemCatalog, MAX_SILVER_COPPER, ROOM_BAG,
    ROOM_STORAGE,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    SpriteKey, UiQuad, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

use crate::role_select::{
    panel_clip_rect, prepend_panel_and_edit_backgrounds, prepend_panel_background,
};

pub(crate) const STORAGE_PANEL_HASH: u32 = 0x4A58_3515;
pub(crate) const STORAGE_SILVER_MODAL_HASH: u32 = 0x4A58_3516;
pub(crate) const STORAGE_PASSWORD_MODAL_HASH: u32 = 0x4A58_3517;

pub const LEGACY_STORAGE_PANEL_HASH: u32 = 0xd869_935d;
pub const LEGACY_STORAGE_DEPOSIT_HASH: u32 = 0x39e0_499c;
pub const LEGACY_STORAGE_WITHDRAW_HASH: u32 = 0x1aba_112e;
pub const LEGACY_STORAGE_PW_ASK_HASH: u32 = 0xab7a_f56a;
pub const LEGACY_STORAGE_PW_SET_HASH: u32 = 0x248f_22a9;
pub const LEGACY_STORAGE_PW_CHANGE_HASH: u32 = 0x6811_a646;

pub(crate) const fn is_storage_panel_hash(hash: u32) -> bool {
    matches!(hash, STORAGE_PANEL_HASH | LEGACY_STORAGE_PANEL_HASH)
}

pub(crate) const fn is_storage_silver_modal_hash(hash: u32) -> bool {
    matches!(
        hash,
        STORAGE_SILVER_MODAL_HASH | LEGACY_STORAGE_DEPOSIT_HASH | LEGACY_STORAGE_WITHDRAW_HASH
    )
}

pub(crate) const fn is_storage_password_modal_hash(hash: u32) -> bool {
    matches!(
        hash,
        STORAGE_PASSWORD_MODAL_HASH
            | LEGACY_STORAGE_PW_ASK_HASH
            | LEGACY_STORAGE_PW_SET_HASH
            | LEGACY_STORAGE_PW_CHANGE_HASH
    )
}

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

/// Normalizes `0xd869935d` (`KUiStoreBox`), promoting `ImgMain` (`232×391`) as root.
pub(crate) fn prepare_legacy_storage_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_STORAGE_PANEL_HASH;
    let img_idx = doc
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case("ImgMain"));
    let main_idx = doc
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case("Main"));
    if let Some(img_idx) = img_idx {
        doc.sections[img_idx].parent_index = None;
        doc.sections[img_idx].implicit_parent = false;
        doc.root = Some(img_idx);
        for (idx, sec) in doc.sections.iter_mut().enumerate() {
            if idx != img_idx && (sec.parent_index.is_none() || sec.parent_index == main_idx) {
                sec.parent_index = Some(img_idx);
                sec.implicit_parent = false;
            }
        }
    } else {
        reparent_unlinked_to_root(&mut doc, "ImgMain");
    }
    for sec in &mut doc.sections {
        if matches!(
            &*sec.name,
            "TxtTitle" | "TxtGold" | "TxtSilver" | "TxtCopper"
        ) {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

/// Normalizes `0x39e0499c` (Deposit) or `0x1aba112e` (Withdraw) (`KUiGetMoney`).
pub(crate) fn prepare_legacy_storage_silver_modal_layout(
    layout: &LayoutDoc,
    target_hash: u32,
) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = target_hash;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if let Some(max_len) = match &*sec.name {
            "EditGold" => Some("6"),
            "EditSilver" | "EditCopper" => Some("2"),
            _ => None,
        } {
            sec.class = WndClass::WndEdit;
            sec.explicit.insert("._WndType", RawValue::text("WndEdit"));
            sec.explicit.insert("MaxLen", RawValue::text(max_len));
        }
    }
    doc
}

/// Normalizes `0xab7af56a` (Ask), `0x248f22a9` (Set), or `0x6811a646` (Change) password modals.
pub(crate) fn prepare_legacy_storage_pw_modal_layout(
    layout: &LayoutDoc,
    target_hash: u32,
) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = target_hash;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if matches!(&*sec.name, "Password" | "NewPassword" | "NewPassConfirm") {
            sec.class = WndClass::WndEdit;
            sec.explicit.insert("._WndType", RawValue::text("WndEdit"));
            sec.explicit.insert("Password", RawValue::text("1"));
            sec.explicit.insert("Height", RawValue::text("14"));
            sec.explicit.insert("MaxLen", RawValue::text("8"));
        }
    }
    doc
}

/// Binds interactive widgets on all 6 legacy Storage screens and strips missing sprites.
pub(crate) fn bind_legacy_storage_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    match screen.hash {
        LEGACY_STORAGE_PANEL_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            for hidden in ["Main", "LockPage"] {
                if screen.tree.find(hidden) != Some(screen.root) {
                    hide_widget(screen, hidden);
                }
            }
            for btn in [
                "BtnClose",
                "BtnPrevPage",
                "BtnNextPage",
                "BtnPutMoney",
                "BtnGetMoney",
                "BtnLock",
                "BtnPassword",
                "BtnSeparate",
            ] {
                set_widget_button(screen, btn, None);
            }
            set_widget_button(screen, "BtnHelp", Some("Open([[help]])"));
            // TODO(FEAT-14-15-01): U-3 keeps storage sorting disabled until its wire operation is verified.
            set_widget_enabled(screen, "BtnSortOut", false);
            strip_missing_sprites(screen, sprite_exists);
        }
        LEGACY_STORAGE_DEPOSIT_HASH | LEGACY_STORAGE_WITHDRAW_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            set_widget_edit(screen, "EditGold", "6", false, None);
            set_widget_edit(screen, "EditSilver", "2", false, None);
            set_widget_edit(screen, "EditCopper", "2", false, None);
            for btn in ["OkBtn", "CancelBtn"] {
                set_widget_button(screen, btn, None);
                ensure_button_idle_frame(screen, btn);
            }
            strip_missing_sprites(screen, sprite_exists);
        }
        LEGACY_STORAGE_PW_ASK_HASH | LEGACY_STORAGE_PW_SET_HASH | LEGACY_STORAGE_PW_CHANGE_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            for field in ["Password", "NewPassword", "NewPassConfirm"] {
                set_widget_edit(screen, field, "8", true, Some(14));
            }
            for btn in [
                "Confirm",
                "Cancel",
                "Close",
                "ForceUnlock",
                "CancelForceUnlock",
            ] {
                set_widget_button(screen, btn, None);
            }
            for btn in ["Confirm", "Cancel", "ForceUnlock", "CancelForceUnlock"] {
                ensure_button_idle_frame(screen, btn);
            }
            strip_missing_sprites(screen, sprite_exists);
        }
        _ => {}
    }
}

/// Syncs dynamic labels and mutually exclusive buttons on legacy Storage screens.
pub(crate) fn sync_legacy_storage_widgets(shell: &mut DawnUiShell, view: &StoragePanelView) {
    let force_pending = view.is_force_unlock_pending();
    for screen in shell.screens_mut() {
        match screen.hash {
            LEGACY_STORAGE_PANEL_HASH => {
                set_text_prop(
                    screen,
                    "TxtPageIndex",
                    &format!("{}/{}", view.active_page + 1, view.unlocked_pages),
                );
                let d = split_copper(view.storage_silver);
                set_text_prop(screen, "TxtGold", &d.gold.to_string());
                set_text_prop(screen, "TxtSilver", &d.silver.to_string());
                set_text_prop(screen, "TxtCopper", &d.copper.to_string());
                set_widget_enabled(screen, "BtnPrevPage", view.active_page > 0);
                set_widget_enabled(
                    screen,
                    "BtnNextPage",
                    view.active_page.saturating_add(1) < view.unlocked_pages,
                );
                set_widget_enabled(screen, "BtnPutMoney", view.is_open);
                set_widget_enabled(
                    screen,
                    "BtnGetMoney",
                    view.is_open && !view.flags.is_gold_locked() && !view.flags.is_box_locked(),
                );
                set_widget_enabled(screen, "BtnLock", view.is_open);
                set_widget_enabled(screen, "BtnPassword", view.is_open);
                set_widget_enabled(screen, "BtnSeparate", view.is_open);
                set_widget_enabled(screen, "BtnHelp", true);
                set_text_prop(
                    screen,
                    "TxtLock",
                    format_store_box_flags_status(view.flags)
                        .as_deref()
                        .unwrap_or(""),
                );
            }
            LEGACY_STORAGE_PW_CHANGE_HASH => {
                set_widget_visible(screen, "ForceUnlock", !force_pending);
                set_widget_enabled(screen, "ForceUnlock", !force_pending);
                set_widget_visible(screen, "CancelForceUnlock", force_pending);
                set_widget_enabled(screen, "CancelForceUnlock", force_pending);
            }
            _ => {}
        }
    }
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
    pub pending_separate: Option<PendingSeparateModal>,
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
        self.pending_separate = None;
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
    OpenLockModal,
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
    OpenSeparateModal,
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
        StorageError::SilverWithdrawLocked => {
            "Storage is locked: cannot withdraw silver".to_owned()
        }
        StorageError::InvalidPassword => "Password must be 3..=8 characters".to_owned(),
        StorageError::InvalidOpCode => "Unsupported storage operation".to_owned(),
    }
}

pub(crate) fn format_store_box_flags_status(flags: StoreBoxFlags) -> Option<String> {
    let mut parts = Vec::new();
    if flags.is_box_locked() {
        parts.push("Locked");
    }
    if flags.is_gold_locked() {
        parts.push("Gold Locked");
    }
    if flags.is_equip_locked() {
        parts.push("Equip Locked");
    }
    if flags.is_password_pending() {
        parts.push("Password Reset Pending");
    }
    (!parts.is_empty()).then(|| parts.join(", "))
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
        view.is_open && !view.flags.is_gold_locked() && !view.flags.is_box_locked(),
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

fn draw_legacy_storage_grid(
    part: &mut DrawList,
    screen: &OpenScreen,
    panel_clip: RectI,
    view: &StoragePanelView,
    ui: &StorageUiState,
    catalog: Option<&ItemCatalog>,
    sprite_exists: &mut impl FnMut(u32) -> bool,
) {
    let Some(grid_id) = screen.tree.find("ItemBox") else {
        return;
    };
    let Some(grid_w) = screen.tree.widget(grid_id) else {
        return;
    };
    if grid_w.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let grid_rect = grid_w.absolute;
    for entry in &view.page_items {
        if entry.x >= STORAGE_GRID_WIDTH || entry.page_y >= STORAGE_GRID_HEIGHT {
            continue;
        }
        let (rect, scissor) = legacy_grid_cell_rect(
            grid_rect,
            panel_clip,
            STORAGE_GRID_WIDTH,
            STORAGE_GRID_HEIGHT,
            entry.x,
            entry.page_y,
        );
        if scissor.is_empty() {
            continue;
        }
        let sprite = resolve_item_icon_sprite(catalog, entry.item.key, &mut *sprite_exists);
        if sprite != SpriteKey::SOLID {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: grid_id,
                key: sprite,
                dst: rect,
                tint: [255, 255, 255, 255],
                scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        } else {
            append_solid_box(
                part,
                grid_id,
                rect,
                [42, 56, 78, 220],
                [136, 164, 202, 255],
                scissor,
            );
            let label = format!("#{}", entry.item.id);
            push_text(
                part,
                grid_id,
                Arc::from(label.as_str()),
                [236, 240, 248],
                rect,
                scissor,
            );
        }
        if ui.selected_storage_item == Some(entry.item.id) {
            append_solid_box(
                part,
                grid_id,
                rect,
                [0, 0, 0, 0],
                [255, 220, 120, 255],
                scissor,
            );
        }
    }
}

pub(crate) fn draw_storage_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &StoragePanelView,
    ui: &StorageUiState,
    catalog: Option<&ItemCatalog>,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash == LEGACY_STORAGE_PANEL_HASH {
        let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        draw_legacy_storage_grid(
            part,
            screen,
            panel_clip,
            view,
            ui,
            catalog,
            &mut sprite_exists,
        );
        let status_text = ui
            .status_banner
            .as_deref()
            .or_else(|| view.last_feedback.as_ref().map(|fb| fb.text.as_str()));
        if screen.tree.find("TxtLock").is_none() {
            if let Some(flags_status) = format_store_box_flags_status(view.flags) {
                let flags_y = if status_text.is_some() {
                    (root.height - 38).max(4)
                } else {
                    (root.height - 20).max(4)
                };
                let (flags_rect, flags_clip) =
                    clipped_rect(root, panel_clip, 8, flags_y, (root.width - 16).max(1), 16);
                if !flags_clip.is_empty() {
                    let color = if view.flags.is_box_locked() || view.flags.is_gold_locked() {
                        [255, 164, 148]
                    } else {
                        [236, 212, 148]
                    };
                    push_text(
                        part,
                        screen.root,
                        Arc::from(flags_status.as_str()),
                        color,
                        flags_rect,
                        flags_clip,
                    );
                }
            }
        }
        if let Some(text) = status_text {
            let (rect, scissor) = clipped_rect(
                root,
                panel_clip,
                8,
                (root.height - 20).max(4),
                (root.width - 16).max(1),
                16,
            );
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
        return;
    }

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

    if let Some(flags_status) = format_store_box_flags_status(view.flags) {
        let (flags_rect, flags_clip) = clipped_rect(root, panel_clip, 120, 8, 176, 20);
        if !flags_clip.is_empty() {
            let color = if view.flags.is_box_locked() || view.flags.is_gold_locked() {
                [255, 164, 148]
            } else {
                [236, 212, 148]
            };
            push_text(
                part,
                screen.root,
                Arc::from(flags_status.as_str()),
                color,
                flags_rect,
                flags_clip,
            );
        }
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
    if matches!(
        screen.hash,
        LEGACY_STORAGE_DEPOSIT_HASH | LEGACY_STORAGE_WITHDRAW_HASH
    ) {
        let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        if let Some(err) = ui.modal_status_banner.as_deref() {
            let (rect, scissor) = clipped_rect(
                root,
                panel_clip,
                4,
                (root.height - 16).max(2),
                (root.width - 8).max(1),
                14,
            );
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
        return;
    }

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
    if matches!(
        screen.hash,
        LEGACY_STORAGE_PW_ASK_HASH | LEGACY_STORAGE_PW_SET_HASH | LEGACY_STORAGE_PW_CHANGE_HASH
    ) {
        let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        let msg = ui
            .modal_status_banner
            .as_deref()
            .or_else(|| view.last_feedback.as_ref().map(|fb| fb.text.as_str()));
        if let Some(text) = msg {
            let (rect, scissor) = clipped_rect(
                root,
                panel_clip,
                4,
                (root.height - 16).max(2),
                (root.width - 8).max(1),
                14,
            );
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
        return;
    }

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

fn topmost_screen_matching(
    shell: &DawnUiShell,
    cursor: PointI,
    pred: impl Fn(u32) -> bool,
) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return pred(screen.hash).then_some(screen);
        }
    }
    None
}

pub(crate) fn storage_cell_at(shell: &DawnUiShell, cursor: PointI) -> Option<(u8, u8)> {
    let screen = topmost_screen_matching(shell, cursor, is_storage_panel_hash)?;
    if screen.hash == LEGACY_STORAGE_PANEL_HASH {
        let grid_id = screen.tree.find("ItemBox")?;
        let grid_w = screen.tree.widget(grid_id)?;
        if grid_w.flags.contains(WidgetFlags::HIDDEN) {
            return None;
        }
        return legacy_grid_cell_at(
            grid_w.absolute,
            STORAGE_GRID_WIDTH,
            STORAGE_GRID_HEIGHT,
            cursor,
        );
    }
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
        .find(|s| is_storage_silver_modal_hash(s.hash))
    {
        if shell.accepts_input(modal.id) {
            let (root, panel_clip) = panel_clip_rect(modal, viewport)?;
            if !panel_clip.contains(cursor) {
                return None;
            }
            if matches!(
                modal.hash,
                LEGACY_STORAGE_DEPOSIT_HASH | LEGACY_STORAGE_WITHDRAW_HASH
            ) {
                if ["EditGold", "EditSilver", "EditCopper"]
                    .iter()
                    .any(|name| widget_hit(modal, name, cursor))
                {
                    return None;
                }
                if widget_hit(modal, "CancelBtn", cursor) {
                    return Some(StorageClickOutcome::CancelSilverModal);
                }
                if widget_hit(modal, "OkBtn", cursor) {
                    ui.silver_draft_copper =
                        parse_gold_silver_coin_edits(modal, "EditGold", "EditSilver", "EditCopper");
                    return Some(StorageClickOutcome::ConfirmSilverTransfer);
                }
                return Some(StorageClickOutcome::Consumed);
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
        .find(|s| is_storage_password_modal_hash(s.hash))
    {
        if shell.accepts_input(modal.id) {
            let (root, panel_clip) = panel_clip_rect(modal, viewport)?;
            if !panel_clip.contains(cursor) {
                return None;
            }
            match modal.hash {
                LEGACY_STORAGE_PW_ASK_HASH => {
                    if widget_hit(modal, "Password", cursor) {
                        return None;
                    }
                    if widget_hit(modal, "Cancel", cursor) || widget_hit(modal, "Close", cursor) {
                        return Some(StorageClickOutcome::CancelPasswordModal);
                    }
                    if widget_hit(modal, "Confirm", cursor) {
                        return Some(if view.is_locked() {
                            StorageClickOutcome::SubmitUnlock
                        } else {
                            StorageClickOutcome::SubmitLock
                        });
                    }
                    return Some(StorageClickOutcome::Consumed);
                }
                LEGACY_STORAGE_PW_SET_HASH => {
                    if ["NewPassword", "NewPassConfirm"]
                        .iter()
                        .any(|name| widget_hit(modal, name, cursor))
                    {
                        return None;
                    }
                    if widget_hit(modal, "Cancel", cursor) || widget_hit(modal, "Close", cursor) {
                        return Some(StorageClickOutcome::CancelPasswordModal);
                    }
                    if widget_hit(modal, "Confirm", cursor) {
                        let new_pw = modal
                            .tree
                            .find("NewPassword")
                            .map(|id| modal.edit_value(id))
                            .unwrap_or_default();
                        let confirm = modal
                            .tree
                            .find("NewPassConfirm")
                            .map(|id| modal.edit_value(id))
                            .unwrap_or_default();
                        if new_pw != confirm {
                            ui.modal_status_banner =
                                Some("New password confirmation does not match".to_owned());
                            return Some(StorageClickOutcome::Consumed);
                        }
                        return Some(StorageClickOutcome::SubmitSetPassword);
                    }
                    return Some(StorageClickOutcome::Consumed);
                }
                LEGACY_STORAGE_PW_CHANGE_HASH => {
                    if ["Password", "NewPassword", "NewPassConfirm"]
                        .iter()
                        .any(|name| widget_hit(modal, name, cursor))
                    {
                        return None;
                    }
                    if widget_hit(modal, "Cancel", cursor) || widget_hit(modal, "Close", cursor) {
                        return Some(StorageClickOutcome::CancelPasswordModal);
                    }
                    if !view.is_force_unlock_pending() && widget_hit(modal, "ForceUnlock", cursor) {
                        return Some(StorageClickOutcome::SubmitPrepareForceUnlock(true));
                    }
                    if view.is_force_unlock_pending()
                        && widget_hit(modal, "CancelForceUnlock", cursor)
                    {
                        return Some(StorageClickOutcome::SubmitPrepareForceUnlock(false));
                    }
                    if widget_hit(modal, "Confirm", cursor) {
                        let new_pw = modal
                            .tree
                            .find("NewPassword")
                            .map(|id| modal.edit_value(id))
                            .unwrap_or_default();
                        let confirm = modal
                            .tree
                            .find("NewPassConfirm")
                            .map(|id| modal.edit_value(id))
                            .unwrap_or_default();
                        if new_pw.is_empty() && confirm.is_empty() {
                            return Some(StorageClickOutcome::SubmitClearPassword);
                        }
                        if new_pw != confirm {
                            ui.modal_status_banner =
                                Some("New password confirmation does not match".to_owned());
                            return Some(StorageClickOutcome::Consumed);
                        }
                        return Some(StorageClickOutcome::SubmitChangePassword);
                    }
                    return Some(StorageClickOutcome::Consumed);
                }
                _ => {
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
        }
    }

    let screen = topmost_screen_matching(shell, cursor, is_storage_panel_hash)?;
    let (root, panel_clip) = panel_clip_rect(screen, viewport)?;
    if !panel_clip.contains(cursor) {
        return None;
    }

    if screen.hash == LEGACY_STORAGE_PANEL_HASH {
        if widget_hit(screen, "BtnClose", cursor) {
            return Some(StorageClickOutcome::ClosePanel);
        }
        if widget_hit(screen, "BtnPrevPage", cursor) && view.active_page > 0 {
            return Some(StorageClickOutcome::SelectPage(
                view.active_page.saturating_sub(1),
            ));
        }
        if widget_hit(screen, "BtnNextPage", cursor)
            && view.active_page.saturating_add(1) < view.unlocked_pages
        {
            return Some(StorageClickOutcome::SelectPage(
                view.active_page.saturating_add(1),
            ));
        }
        if view.is_open && widget_hit(screen, "BtnPutMoney", cursor) {
            return Some(StorageClickOutcome::OpenSilverModal(
                SilverModalMode::Deposit,
            ));
        }
        if view.is_open
            && !view.flags.is_gold_locked()
            && !view.flags.is_box_locked()
            && widget_hit(screen, "BtnGetMoney", cursor)
        {
            return Some(StorageClickOutcome::OpenSilverModal(
                SilverModalMode::Withdraw,
            ));
        }
        if view.is_open && widget_hit(screen, "BtnLock", cursor) {
            return Some(StorageClickOutcome::OpenLockModal);
        }
        if view.is_open && widget_hit(screen, "BtnPassword", cursor) {
            return Some(StorageClickOutcome::OpenPasswordModal);
        }
        if view.is_open && widget_hit(screen, "BtnSeparate", cursor) {
            return Some(StorageClickOutcome::OpenSeparateModal);
        }
        if let Some((gx, gy)) = storage_cell_at(shell, cursor) {
            let found = view
                .page_items
                .iter()
                .find(|entry| entry.x == gx && entry.page_y == gy);
            ui.selected_storage_item = found.map(|entry| entry.item.id);
            return Some(StorageClickOutcome::Consumed);
        }
        return Some(StorageClickOutcome::Consumed);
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
        .find(|s| is_storage_password_modal_hash(s.hash))
    else {
        return (String::new(), String::new());
    };
    match modal.hash {
        LEGACY_STORAGE_PW_ASK_HASH => {
            let pw = modal
                .tree
                .find("Password")
                .map(|id| modal.edit_value(id))
                .unwrap_or_default();
            (pw, String::new())
        }
        LEGACY_STORAGE_PW_SET_HASH => {
            let new_pw = modal
                .tree
                .find("NewPassword")
                .map(|id| modal.edit_value(id))
                .unwrap_or_default();
            (new_pw, String::new())
        }
        LEGACY_STORAGE_PW_CHANGE_HASH => {
            let pw = modal
                .tree
                .find("Password")
                .map(|id| modal.edit_value(id))
                .unwrap_or_default();
            let new_pw = modal
                .tree
                .find("NewPassword")
                .map(|id| modal.edit_value(id))
                .unwrap_or_default();
            (pw, new_pw)
        }
        _ => {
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
    }
}

pub(crate) fn clear_password_modal_inputs(shell: &mut DawnUiShell) {
    if let Some(modal) = shell
        .screens_mut()
        .iter_mut()
        .rev()
        .find(|s| is_storage_password_modal_hash(s.hash))
    {
        for field in [
            STORAGE_PW_INPUT,
            STORAGE_NEW_PW_INPUT,
            "Password",
            "NewPassword",
            "NewPassConfirm",
        ] {
            if let Some(id) = modal.tree.find(field) {
                modal.clear_edit(id);
            }
        }
    }
}

pub(crate) fn clear_silver_modal_inputs(shell: &mut DawnUiShell) {
    if let Some(modal) = shell
        .screens_mut()
        .iter_mut()
        .rev()
        .find(|s| is_storage_silver_modal_hash(s.hash))
    {
        for field in ["EditGold", "EditSilver", "EditCopper"] {
            if let Some(id) = modal.tree.find(field) {
                modal.clear_edit(id);
            }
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

pub(crate) const STORAGE_SEPARATE_MODAL_HASH: u32 = 0x4A58_3518;

const SEPARATE_DEC_GEOM: (i32, i32, i32, i32) = (20, 68, 32, 24);
const SEPARATE_COUNT_GEOM: (i32, i32, i32, i32) = (56, 68, 168, 24);
const SEPARATE_INC_GEOM: (i32, i32, i32, i32) = (228, 68, 32, 24);
const SEPARATE_OK_GEOM: (i32, i32, i32, i32) = (20, 104, 114, 24);
const SEPARATE_CANCEL_GEOM: (i32, i32, i32, i32) = (146, 104, 114, 24);

const STORAGE_SEPARATE_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=260\n\
Top=170\n\
Width=280\n\
Height=142\n\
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
$Text=SPLIT STACK\n";

/// Builds the layout document for `KUiTradeConfirmSeparate` (`STORAGE_SEPARATE_MODAL_HASH`).
pub(crate) fn storage_separate_modal_layout() -> LayoutDoc {
    parse_layout(STORAGE_SEPARATE_MODAL_INI, STORAGE_SEPARATE_MODAL_HASH)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingSeparateModal {
    pub item_id: u32,
    pub item_name: String,
    pub max_split: u16,
    pub count: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SeparateModalOutcome {
    Consumed,
    Confirm { item_id: u32, split_count: u16 },
    Cancel,
}

pub(crate) fn open_separate_modal(
    shell: &mut DawnUiShell,
    pending: &mut Option<PendingSeparateModal>,
    item_id: u32,
    item_name: String,
    stack_qty: u16,
) -> bool {
    if stack_qty < 2 || !shell.open_modal(STORAGE_SEPARATE_MODAL_HASH) {
        return false;
    }
    *pending = Some(PendingSeparateModal {
        item_id,
        item_name,
        max_split: stack_qty - 1,
        count: 1,
    });
    true
}

pub(crate) fn handle_separate_modal_click(
    shell: &DawnUiShell,
    cursor: PointI,
    pending: &mut Option<PendingSeparateModal>,
) -> Option<SeparateModalOutcome> {
    let modal = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == STORAGE_SEPARATE_MODAL_HASH)?;
    if !shell.accepts_input(modal.id) {
        return None;
    }
    let (root, panel_clip) = panel_clip_rect(modal, shell.viewport())?;
    if !panel_clip.contains(cursor) {
        return None;
    }
    let state = pending.as_mut()?;
    let dec = clipped_rect(
        root,
        panel_clip,
        SEPARATE_DEC_GEOM.0,
        SEPARATE_DEC_GEOM.1,
        SEPARATE_DEC_GEOM.2,
        SEPARATE_DEC_GEOM.3,
    )
    .1;
    if !dec.is_empty() && dec.contains(cursor) {
        state.count = state.count.saturating_sub(1).clamp(1, state.max_split);
        return Some(SeparateModalOutcome::Consumed);
    }
    let inc = clipped_rect(
        root,
        panel_clip,
        SEPARATE_INC_GEOM.0,
        SEPARATE_INC_GEOM.1,
        SEPARATE_INC_GEOM.2,
        SEPARATE_INC_GEOM.3,
    )
    .1;
    if !inc.is_empty() && inc.contains(cursor) {
        state.count = state.count.saturating_add(1).clamp(1, state.max_split);
        return Some(SeparateModalOutcome::Consumed);
    }
    let ok = clipped_rect(
        root,
        panel_clip,
        SEPARATE_OK_GEOM.0,
        SEPARATE_OK_GEOM.1,
        SEPARATE_OK_GEOM.2,
        SEPARATE_OK_GEOM.3,
    )
    .1;
    if !ok.is_empty() && ok.contains(cursor) {
        return Some(SeparateModalOutcome::Confirm {
            item_id: state.item_id,
            split_count: state.count.clamp(1, state.max_split),
        });
    }
    let cancel = clipped_rect(
        root,
        panel_clip,
        SEPARATE_CANCEL_GEOM.0,
        SEPARATE_CANCEL_GEOM.1,
        SEPARATE_CANCEL_GEOM.2,
        SEPARATE_CANCEL_GEOM.3,
    )
    .1;
    if !cancel.is_empty() && cancel.contains(cursor) {
        return Some(SeparateModalOutcome::Cancel);
    }
    Some(SeparateModalOutcome::Consumed)
}

pub(crate) fn draw_separate_modal_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    pending: Option<&PendingSeparateModal>,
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
    if let Some(state) = pending {
        let (name_rect, name_clip) = clipped_rect(root, panel_clip, 20, 38, 240, 20);
        if !name_clip.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(format!("{} (max {})", state.item_name, state.max_split).as_str()),
                [240, 244, 250],
                name_rect,
                name_clip,
            );
        }
        let (cnt_rect, cnt_clip) = clipped_rect(
            root,
            panel_clip,
            SEPARATE_COUNT_GEOM.0,
            SEPARATE_COUNT_GEOM.1,
            SEPARATE_COUNT_GEOM.2,
            SEPARATE_COUNT_GEOM.3,
        );
        if !cnt_clip.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(format!("Split: {}", state.count).as_str()),
                [255, 232, 160],
                cnt_rect,
                cnt_clip,
            );
        }
    }
    for (geom, label) in [
        (SEPARATE_DEC_GEOM, "-"),
        (SEPARATE_INC_GEOM, "+"),
        (SEPARATE_OK_GEOM, "OK"),
        (SEPARATE_CANCEL_GEOM, "Cancel"),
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
        push_text(
            part,
            screen.root,
            Arc::from(label),
            [242, 242, 246],
            rect,
            scissor,
        );
    }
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
        use jx2_ui::{f4_bag_cell_at, F4_INVENTORY_HASH};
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

    #[test]
    fn separate_modal_steps_clamps_and_confirms_split_count() {
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![storage_separate_modal_layout()]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut pending = None;
        assert!(!open_separate_modal(
            &mut shell,
            &mut pending,
            1,
            "Herb".to_owned(),
            1
        ));
        assert!(open_separate_modal(
            &mut shell,
            &mut pending,
            42,
            "Herb".to_owned(),
            5
        ));
        let modal = shell.screens().last().unwrap();
        let (root, clip) = panel_clip_rect(modal, shell.viewport()).unwrap();

        let dec_pt = clipped_rect(
            root,
            clip,
            SEPARATE_DEC_GEOM.0,
            SEPARATE_DEC_GEOM.1,
            SEPARATE_DEC_GEOM.2,
            SEPARATE_DEC_GEOM.3,
        )
        .0
        .center();
        let inc_pt = clipped_rect(
            root,
            clip,
            SEPARATE_INC_GEOM.0,
            SEPARATE_INC_GEOM.1,
            SEPARATE_INC_GEOM.2,
            SEPARATE_INC_GEOM.3,
        )
        .0
        .center();
        let ok_pt = clipped_rect(
            root,
            clip,
            SEPARATE_OK_GEOM.0,
            SEPARATE_OK_GEOM.1,
            SEPARATE_OK_GEOM.2,
            SEPARATE_OK_GEOM.3,
        )
        .0
        .center();

        // Clamp lower bound at 1.
        assert_eq!(
            handle_separate_modal_click(&shell, dec_pt, &mut pending),
            Some(SeparateModalOutcome::Consumed)
        );
        assert_eq!(pending.as_ref().unwrap().count, 1);

        // Increment up to max_split (5 - 1 = 4) and clamp.
        for _ in 0..5 {
            assert_eq!(
                handle_separate_modal_click(&shell, inc_pt, &mut pending),
                Some(SeparateModalOutcome::Consumed)
            );
        }
        assert_eq!(pending.as_ref().unwrap().count, 4);

        assert_eq!(
            handle_separate_modal_click(&shell, ok_pt, &mut pending),
            Some(SeparateModalOutcome::Confirm {
                item_id: 42,
                split_count: 4,
            })
        );
    }
}
