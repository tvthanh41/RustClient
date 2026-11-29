use std::sync::Arc;

use jx2_app::{TradeError, TradePanelView, TradeStage, TRADE_GRID_HEIGHT, TRADE_GRID_WIDTH};
use jx2_item::split_copper;
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd,
    WidgetFlags, WidgetId,
};

pub(crate) const TRADE_PANEL_HASH: u32 = 0x4A58_350F;
pub(crate) const TRADE_INVITE_HASH: u32 = 0x4A58_3510;

const CELL_W: i32 = 48;
const CELL_H: i32 = 28;
const CELL_GAP: i32 = 4;

const PARTNER_GRID_X: i32 = 14;
const SELF_GRID_X: i32 = 270;
const GRID_Y: i32 = 52;

const SILVER_Y: i32 = 216;
const STATUS_Y: i32 = 234;
const SILVER_BTN_Y: i32 = 256;
const ITEM_BTN_Y: i32 = 286;
const ACTION_BTN_Y: i32 = 318;
const NOTICE_Y: i32 = 348;
const BANNER_Y: i32 = 362;

const INVITE_BTN_Y: i32 = 58;
const INVITE_BTN_H: i32 = 24;

const TRADE_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=140\n\
Top=56\n\
Width=520\n\
Height=380\n\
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
$Text=TRADE\n";

const TRADE_INVITE_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=140\n\
Width=320\n\
Height=110\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=12\n\
Top=8\n\
Width=220\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=TRADE INVITE\n";

/// Builds the layout document for `KUiTrade` (`TRADE_PANEL_HASH`).
pub(crate) fn trade_panel_layout() -> LayoutDoc {
    parse_layout(TRADE_PANEL_INI, TRADE_PANEL_HASH)
}

/// Builds the layout document for the incoming trade invitation prompt (`TRADE_INVITE_HASH`).
pub(crate) fn trade_invite_layout() -> LayoutDoc {
    parse_layout(TRADE_INVITE_INI, TRADE_INVITE_HASH)
}

#[derive(Debug, Default)]
pub(crate) struct TradeUiState {
    pub offer_copper_draft: i32,
    pub status_banner: Option<String>,
    pub dismissed_screen_hash: Option<u32>,
    last_synced_self_silver: i32,
}

impl TradeUiState {
    /// Syncs `offer_copper_draft` when the authoritative `self_silver` changes.
    pub(crate) fn sync_from_view(&mut self, view: &TradePanelView) {
        if self.last_synced_self_silver != view.self_silver {
            self.offer_copper_draft = view.self_silver;
            self.last_synced_self_silver = view.self_silver;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TradeAction {
    ReplyInvite(bool),
    OfferBagItem,
    GetItem(u8, u8),
    SetSilver(i32),
    Lock,
    Confirm,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TradeClickOutcome {
    Consumed,
    Action(TradeAction),
}

#[derive(Debug, Clone, Copy)]
enum TradeButtonKind {
    StepCopper(i32),
    ClearCopper,
    Action(TradeAction),
}

struct TradeButton {
    label: String,
    kind: TradeButtonKind,
    enabled: bool,
    rect: RectI,
    scissor: RectI,
}

/// Formats copper-denominated silver into `Xg Ys Zc` via `split_copper`.
pub(crate) fn format_copper(amount: i32) -> String {
    let denom = split_copper(amount);
    format!("{}g {}s {}c", denom.gold, denom.silver, denom.copper)
}

/// Formats a client-side trade error into a user-visible status banner.
pub(crate) fn format_trade_error(err: TradeError) -> String {
    match err {
        TradeError::Disconnected => "Disconnected: cannot send trade command".to_owned(),
        TradeError::ItemsNotConfigured => "Inventory not ready for trade".to_owned(),
        TradeError::Busy => "Cannot trade while busy or already trading".to_owned(),
        TradeError::InvalidTarget => "Invalid trade target".to_owned(),
        TradeError::NoPendingInvite => "No pending trade invitation".to_owned(),
        TradeError::NotActive => "No active trade session".to_owned(),
        TradeError::SelfAlreadyLocked => "Trade offer is already locked".to_owned(),
        TradeError::SelfNotLocked => "Lock your offer before confirming".to_owned(),
        TradeError::PartnerNotLocked => "Wait for partner to lock first".to_owned(),
        TradeError::AlreadyConfirmed => "Trade already confirmed".to_owned(),
        TradeError::ConfirmCooldownActive { remaining_ms } => {
            format!("Confirm available in {}s", remaining_ms.div_ceil(1000))
        }
        TradeError::ItemNotFound => "No bag item available to offer".to_owned(),
        TradeError::ItemAlreadyOffered => "Item is already offered".to_owned(),
        TradeError::InvalidLocation => "Invalid trade slot".to_owned(),
        TradeError::SlotOccupied => "No free trade slot available".to_owned(),
        TradeError::InvalidSilverAmount => "Invalid silver offer amount".to_owned(),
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

fn grid_cell_rect(root: RectI, panel_clip: RectI, base_x: i32, gx: u8, gy: u8) -> (RectI, RectI) {
    let x = base_x + i32::from(gx) * (CELL_W + CELL_GAP);
    let y = GRID_Y + i32::from(gy) * (CELL_H + CELL_GAP);
    clipped_rect(root, panel_clip, x, y, CELL_W, CELL_H)
}

fn push_button(
    out: &mut Vec<TradeButton>,
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
    label: String,
    kind: TradeButtonKind,
    enabled: bool,
) {
    let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
    if !scissor.is_empty() {
        out.push(TradeButton {
            label,
            kind,
            enabled,
            rect,
            scissor,
        });
    }
}

fn confirm_button_label(view: &TradePanelView) -> String {
    if view.confirm_cooldown_remaining_ms > 0 {
        let secs = view.confirm_cooldown_remaining_ms.div_ceil(1000);
        format!("CONFIRM ({secs}s)")
    } else {
        "CONFIRM".to_owned()
    }
}

fn trade_buttons(root: RectI, panel_clip: RectI, view: &TradePanelView) -> Vec<TradeButton> {
    let mut out = Vec::new();
    let unlocked = !view.self_locked;
    let can_confirm = view.self_locked
        && view.partner_locked
        && !view.self_confirmed
        && view.confirm_cooldown_remaining_ms == 0;

    push_button(
        &mut out,
        root,
        panel_clip,
        (254, SILVER_BTN_Y, 40, 24),
        "+1G".to_owned(),
        TradeButtonKind::StepCopper(10_000),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (297, SILVER_BTN_Y, 44, 24),
        "+10S".to_owned(),
        TradeButtonKind::StepCopper(1_000),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (344, SILVER_BTN_Y, 40, 24),
        "+1C".to_owned(),
        TradeButtonKind::StepCopper(1),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (387, SILVER_BTN_Y, 48, 24),
        "CLEAR".to_owned(),
        TradeButtonKind::ClearCopper,
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (438, SILVER_BTN_Y, 70, 24),
        "SET OFFER".to_owned(),
        TradeButtonKind::Action(TradeAction::SetSilver(0)),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (PARTNER_GRID_X, ITEM_BTN_Y, 152, 24),
        "OFFER BAG ITEM".to_owned(),
        TradeButtonKind::Action(TradeAction::OfferBagItem),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (PARTNER_GRID_X, ACTION_BTN_Y, 110, 26),
        "LOCK".to_owned(),
        TradeButtonKind::Action(TradeAction::Lock),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (134, ACTION_BTN_Y, 150, 26),
        confirm_button_label(view),
        TradeButtonKind::Action(TradeAction::Confirm),
        can_confirm,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (294, ACTION_BTN_Y, 110, 26),
        "CANCEL".to_owned(),
        TradeButtonKind::Action(TradeAction::Cancel),
        true,
    );
    out
}

fn draw_grid(
    part: &mut DrawList,
    widget: WidgetId,
    root: RectI,
    panel_clip: RectI,
    base_x: i32,
    items: &[jx2_app::TradeItemEntry],
    locked: bool,
) {
    for gy in 0..TRADE_GRID_HEIGHT {
        for gx in 0..TRADE_GRID_WIDTH {
            let (rect, scissor) = grid_cell_rect(root, panel_clip, base_x, gx, gy);
            if scissor.is_empty() {
                continue;
            }
            let entry = items.iter().find(|e| e.x == gx && e.y == gy);
            let (fill, border) = if entry.is_some() {
                if locked {
                    ([46, 52, 68, 230], [116, 128, 150, 255])
                } else {
                    ([44, 62, 86, 230], [128, 160, 200, 255])
                }
            } else {
                ([24, 28, 38, 220], [72, 82, 98, 255])
            };
            append_solid_box(part, widget, rect, fill, border, scissor);
            if let Some(entry) = entry {
                let label = format!("#{}", entry.item.key.particular);
                push_text(
                    part,
                    widget,
                    Arc::from(label.as_str()),
                    [235, 240, 248],
                    rect,
                    scissor,
                );
            }
        }
    }
}

/// Draws the incoming trade invitation prompt (`TRADE_INVITE_HASH`).
pub(crate) fn draw_trade_invite_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &TradePanelView,
    ui: &TradeUiState,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return;
    }

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root.absolute,
        [20, 24, 34, 236],
        [128, 140, 164, 255],
        panel_clip,
    );
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let TradeStage::InvitePrompt { requester_name, .. } = &view.stage else {
        return;
    };

    let (msg_rect, msg_clip) = clipped_rect(root.absolute, panel_clip, 12, 32, 296, 20);
    if !msg_clip.is_empty() {
        let msg = format!("{requester_name} wants to trade");
        push_text(
            part,
            screen.root,
            Arc::from(msg.as_str()),
            [236, 240, 248],
            msg_rect,
            msg_clip,
        );
    }

    let (accept_rect, accept_clip) = clipped_rect(
        root.absolute,
        panel_clip,
        56,
        INVITE_BTN_Y,
        96,
        INVITE_BTN_H,
    );
    if !accept_clip.is_empty() {
        append_solid_box(
            part,
            screen.root,
            accept_rect,
            [40, 68, 52, 235],
            [116, 180, 140, 255],
            accept_clip,
        );
        push_text(
            part,
            screen.root,
            Arc::from("ACCEPT"),
            [240, 248, 240],
            accept_rect,
            accept_clip,
        );
    }

    let (decline_rect, decline_clip) = clipped_rect(
        root.absolute,
        panel_clip,
        168,
        INVITE_BTN_Y,
        96,
        INVITE_BTN_H,
    );
    if !decline_clip.is_empty() {
        append_solid_box(
            part,
            screen.root,
            decline_rect,
            [64, 36, 40, 235],
            [168, 100, 108, 255],
            decline_clip,
        );
        push_text(
            part,
            screen.root,
            Arc::from("DECLINE"),
            [248, 232, 232],
            decline_rect,
            decline_clip,
        );
    }

    if let Some(banner) = ui.status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 12, 86, 296, 16);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(banner),
                [255, 140, 120],
                rect,
                scissor,
            );
        }
    }
}

/// Draws the `KUiTrade` overlay (`TRADE_PANEL_HASH`) strictly from `TradePanelView`.
pub(crate) fn draw_trade_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &TradePanelView,
    ui: &TradeUiState,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return;
    }

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root.absolute,
        [20, 24, 34, 232],
        [120, 130, 150, 255],
        panel_clip,
    );
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let (partner_name, partner_level) = match &view.stage {
        TradeStage::Active {
            partner_name,
            partner_level,
            ..
        } => (partner_name.as_str(), *partner_level),
        _ => ("", 0),
    };

    let (p_hdr_rect, p_hdr_clip) =
        clipped_rect(root.absolute, panel_clip, PARTNER_GRID_X, 32, 236, 18);
    if !p_hdr_clip.is_empty() {
        let label = format!("PARTNER: {partner_name} Lv.{partner_level}");
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [255, 216, 128],
            p_hdr_rect,
            p_hdr_clip,
        );
    }

    let (s_hdr_rect, s_hdr_clip) =
        clipped_rect(root.absolute, panel_clip, SELF_GRID_X, 32, 236, 18);
    if !s_hdr_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("SELF OFFER"),
            [255, 216, 128],
            s_hdr_rect,
            s_hdr_clip,
        );
    }

    draw_grid(
        part,
        screen.root,
        root.absolute,
        panel_clip,
        PARTNER_GRID_X,
        &view.partner_items,
        true,
    );
    draw_grid(
        part,
        screen.root,
        root.absolute,
        panel_clip,
        SELF_GRID_X,
        &view.self_items,
        view.self_locked,
    );

    let (p_silver_rect, p_silver_clip) =
        clipped_rect(root.absolute, panel_clip, PARTNER_GRID_X, SILVER_Y, 236, 16);
    if !p_silver_clip.is_empty() {
        let label = format!("PARTNER SILVER: {}", format_copper(view.partner_silver));
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [230, 234, 242],
            p_silver_rect,
            p_silver_clip,
        );
    }

    let (p_status_rect, p_status_clip) =
        clipped_rect(root.absolute, panel_clip, PARTNER_GRID_X, STATUS_Y, 236, 16);
    if !p_status_clip.is_empty() {
        let status = if view.partner_confirmed {
            "PARTNER: CONFIRMED"
        } else if view.partner_locked {
            "PARTNER: LOCKED"
        } else {
            "PARTNER: EDITING"
        };
        let color = if view.partner_confirmed {
            [140, 235, 160]
        } else if view.partner_locked {
            [255, 224, 128]
        } else {
            [190, 200, 216]
        };
        push_text(
            part,
            screen.root,
            Arc::from(status),
            color,
            p_status_rect,
            p_status_clip,
        );
    }

    let (bag_rect, bag_clip) =
        clipped_rect(root.absolute, panel_clip, SELF_GRID_X, SILVER_Y, 236, 16);
    if !bag_clip.is_empty() {
        let label = format!("BAG SILVER: {}", format_copper(view.bag_silver));
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [200, 220, 245],
            bag_rect,
            bag_clip,
        );
    }

    let (offer_rect, offer_clip) =
        clipped_rect(root.absolute, panel_clip, SELF_GRID_X, STATUS_Y, 236, 16);
    if !offer_clip.is_empty() {
        let shown = if view.self_locked {
            view.self_silver
        } else {
            ui.offer_copper_draft
        };
        let label = format!("OFFER: {}", format_copper(shown));
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [255, 232, 160],
            offer_rect,
            offer_clip,
        );
    }

    // Extra currencies (Yinpiao / special currency) remain disabled/omitted per U-1.
    let (extra_rect, extra_clip) =
        clipped_rect(root.absolute, panel_clip, 254, ITEM_BTN_Y + 4, 252, 16);
    if !extra_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("SPECIAL CURRENCY: DISABLED"),
            [110, 118, 132],
            extra_rect,
            extra_clip,
        );
    }

    for btn in trade_buttons(root.absolute, panel_clip, view) {
        let (fill, border, text_color) = if btn.enabled {
            ([36, 48, 68, 235], [116, 140, 176, 255], [240, 244, 250])
        } else {
            ([26, 30, 38, 220], [72, 78, 90, 255], [120, 128, 140])
        };
        append_solid_box(part, screen.root, btn.rect, fill, border, btn.scissor);
        push_text(
            part,
            screen.root,
            Arc::from(btn.label.as_str()),
            text_color,
            btn.rect,
            btn.scissor,
        );
    }

    if let Some(notice) = view.last_notice.as_ref() {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 14, NOTICE_Y, 492, 14);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(notice.text.as_str()),
                [255, 224, 128],
                rect,
                scissor,
            );
        }
    }

    if let Some(banner) = ui.status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 14, BANNER_Y, 492, 16);
        if !scissor.is_empty() {
            append_solid_box(
                part,
                screen.root,
                rect,
                [44, 22, 26, 235],
                [160, 72, 72, 255],
                scissor,
            );
            push_text(
                part,
                screen.root,
                Arc::from(banner),
                [255, 140, 120],
                rect,
                scissor,
            );
        }
    }
}

/// Handles a left click on the incoming trade invite prompt (`TRADE_INVITE_HASH`).
pub(crate) fn handle_trade_invite_click(
    shell: &DawnUiShell,
    view: &TradePanelView,
    cursor: PointI,
) -> Option<TradeClickOutcome> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.tree.hit_test(cursor).is_some())?;
    if screen.hash != TRADE_INVITE_HASH || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    if !matches!(view.stage, TradeStage::InvitePrompt { .. }) {
        return Some(TradeClickOutcome::Consumed);
    }

    let (w, h) = shell.viewport();
    let viewport_rect = RectI::new(0, 0, w.max(1), h.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return None;
    }

    let (_, accept_clip) = clipped_rect(
        root.absolute,
        panel_clip,
        56,
        INVITE_BTN_Y,
        96,
        INVITE_BTN_H,
    );
    if !accept_clip.is_empty() && accept_clip.contains(cursor) {
        return Some(TradeClickOutcome::Action(TradeAction::ReplyInvite(true)));
    }
    let (_, decline_clip) = clipped_rect(
        root.absolute,
        panel_clip,
        168,
        INVITE_BTN_Y,
        96,
        INVITE_BTN_H,
    );
    if !decline_clip.is_empty() && decline_clip.contains(cursor) {
        return Some(TradeClickOutcome::Action(TradeAction::ReplyInvite(false)));
    }
    Some(TradeClickOutcome::Consumed)
}

/// Handles a left click on `KUiTrade` (`TRADE_PANEL_HASH`), updating draft silver or returning an action.
pub(crate) fn handle_trade_click(
    shell: &DawnUiShell,
    view: &TradePanelView,
    cursor: PointI,
    ui: &mut TradeUiState,
) -> Option<TradeClickOutcome> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.tree.hit_test(cursor).is_some())?;
    if screen.hash != TRADE_PANEL_HASH || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }

    let (w, h) = shell.viewport();
    let viewport_rect = RectI::new(0, 0, w.max(1), h.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return None;
    }

    ui.sync_from_view(view);

    if !view.self_locked {
        for entry in &view.self_items {
            let (_, scissor) =
                grid_cell_rect(root.absolute, panel_clip, SELF_GRID_X, entry.x, entry.y);
            if !scissor.is_empty() && scissor.contains(cursor) {
                return Some(TradeClickOutcome::Action(TradeAction::GetItem(
                    entry.x, entry.y,
                )));
            }
        }
    }

    let Some(btn) = trade_buttons(root.absolute, panel_clip, view)
        .into_iter()
        .find(|b| b.scissor.contains(cursor))
    else {
        return Some(TradeClickOutcome::Consumed);
    };

    if !btn.enabled {
        return Some(TradeClickOutcome::Consumed);
    }

    match btn.kind {
        TradeButtonKind::StepCopper(delta) => {
            ui.offer_copper_draft = ui
                .offer_copper_draft
                .saturating_add(delta)
                .clamp(0, view.bag_silver.max(0));
            ui.status_banner = None;
            Some(TradeClickOutcome::Consumed)
        }
        TradeButtonKind::ClearCopper => {
            ui.offer_copper_draft = 0;
            ui.status_banner = None;
            Some(TradeClickOutcome::Consumed)
        }
        TradeButtonKind::Action(TradeAction::SetSilver(_)) => Some(TradeClickOutcome::Action(
            TradeAction::SetSilver(ui.offer_copper_draft),
        )),
        TradeButtonKind::Action(action) => Some(TradeClickOutcome::Action(action)),
    }
}
