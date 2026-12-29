use std::sync::Arc;

use jx2_social::{PartyMemberView, PartyPanelView, PartyRoleState};
use jx2_ui::render::append_solid_box;
use jx2_ui::{DawnUiShell, DrawList, PointI, RectI};

use super::super::ui_helpers::push_text;
use super::{hit_party_hud_member, PartyUiState, PARTY_HUD_TOOLTIP_DRAW_TAG};

// TODO(FEAT-24-04): U-24-1 orphaned party HUD menu surface; decide wire vs delete in dedicated task.
/// Click menu action dispatched from `KUiTeamOverview` (`0x0fd376e4`) context menu.
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): wire into host.rs KUiTeamOverview click dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PartyHudMenuAction {
    Opened,
    Whisper(String),
    Target(u32),
    InviteTrade(u32),
    InspectStall(u32),
    KickMember(u32),
    TransferLeader(u32),
    LeaveParty,
    Close,
}

/// Opens the `KUiTeamOverview` (`0x0fd376e4`) click menu for `member` anchored at `anchor`.
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): hook into host.rs KUiTeamOverview click dispatch.
pub(crate) fn open_party_hud_menu(ui: &mut PartyUiState, member: &PartyMemberView, anchor: PointI) {
    ui.hud_menu_member_dw_id = Some(member.dw_id);
    ui.hud_menu_member_name = Some(member.name.clone());
    ui.hud_menu_anchor = Some(anchor);
}

#[allow(dead_code)]
fn party_hud_menu_items(
    view: &PartyPanelView,
    member_dw_id: u32,
    member_name: &str,
) -> Vec<(&'static str, PartyHudMenuAction)> {
    let mut items = vec![
        (
            "Whisper",
            PartyHudMenuAction::Whisper(member_name.to_owned()),
        ),
        ("Target", PartyHudMenuAction::Target(member_dw_id)),
        ("Trade", PartyHudMenuAction::InviteTrade(member_dw_id)),
        (
            "Inspect Stall",
            PartyHudMenuAction::InspectStall(member_dw_id),
        ),
    ];
    if view.role == PartyRoleState::Leader {
        items.push((
            "Appoint Leader",
            PartyHudMenuAction::TransferLeader(member_dw_id),
        ));
        items.push(("Kick", PartyHudMenuAction::KickMember(member_dw_id)));
    } else if view.role == PartyRoleState::Member {
        items.push(("Leave Party", PartyHudMenuAction::LeaveParty));
    }
    items.push(("Close", PartyHudMenuAction::Close));
    items
}

#[allow(dead_code)]
fn party_hud_menu_rects(
    viewport: (i32, i32),
    anchor: PointI,
    item_count: usize,
) -> Option<(RectI, RectI, Vec<RectI>)> {
    if item_count == 0 {
        return None;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let w = 116;
    let row_h = 18;
    let h = (item_count as i32) * row_h + 8;
    let x = anchor.x.min(viewport_rect.width - w).max(0);
    let y = anchor.y.min(viewport_rect.height - h).max(0);
    let menu_rect = RectI::new(x, y, w, h);
    let menu_clip = menu_rect.intersect(&viewport_rect);
    if menu_clip.is_empty() {
        return None;
    }
    let rows = (0..item_count)
        .map(|i| {
            RectI::new(
                menu_rect.x + 4,
                menu_rect.y + 4 + (i as i32) * row_h,
                w - 8,
                row_h,
            )
        })
        .collect();
    Some((menu_rect, menu_clip, rows))
}

/// Draws the `KUiTeamOverview` context menu when opened on [`PartyUiState`].
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): hook into host.rs overlay draw.
pub(crate) fn draw_party_hud_menu_overlay(
    shell: &DawnUiShell,
    list: &mut DrawList,
    viewport: (i32, i32),
    view: &PartyPanelView,
    ui: &PartyUiState,
) {
    if shell.has_modal() {
        return;
    }
    let (Some(dw_id), Some(name), Some(anchor)) = (
        ui.hud_menu_member_dw_id,
        ui.hud_menu_member_name.as_deref(),
        ui.hud_menu_anchor,
    ) else {
        return;
    };
    let items = party_hud_menu_items(view, dw_id, name);
    let Some((menu_rect, menu_clip, rows)) = party_hud_menu_rects(viewport, anchor, items.len())
    else {
        return;
    };
    append_solid_box(
        list,
        PARTY_HUD_TOOLTIP_DRAW_TAG,
        menu_rect,
        [20, 24, 34, 240],
        [180, 156, 72, 255],
        menu_clip,
    );
    for ((label, _), row_rect) in items.into_iter().zip(rows) {
        let scissor = row_rect.intersect(&menu_clip);
        if !scissor.is_empty() {
            push_text(
                list,
                PARTY_HUD_TOOLTIP_DRAW_TAG,
                Arc::from(label),
                [240, 244, 250],
                row_rect,
                scissor,
            );
        }
    }
}

/// Handles clicks inside the `KUiTeamOverview` context menu or opens it for a hit teammate card.
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): hook into host.rs KUiTeamOverview click dispatch.
pub(crate) fn handle_party_hud_menu_click(
    shell: &DawnUiShell,
    view: &PartyPanelView,
    members: &[PartyMemberView],
    local_dw_id: Option<u32>,
    cursor: PointI,
    ui: &mut PartyUiState,
) -> Option<PartyHudMenuAction> {
    if let (Some(dw_id), Some(name), Some(anchor)) = (
        ui.hud_menu_member_dw_id,
        ui.hud_menu_member_name.clone(),
        ui.hud_menu_anchor,
    ) {
        let items = party_hud_menu_items(view, dw_id, &name);
        if let Some((_, menu_clip, rows)) =
            party_hud_menu_rects(shell.viewport(), anchor, items.len())
        {
            if menu_clip.contains(cursor) {
                for ((_, action), row_rect) in items.into_iter().zip(rows) {
                    if row_rect.intersect(&menu_clip).contains(cursor) {
                        ui.hud_menu_member_dw_id = None;
                        ui.hud_menu_member_name = None;
                        ui.hud_menu_anchor = None;
                        return Some(action);
                    }
                }
            }
        }
        ui.hud_menu_member_dw_id = None;
        ui.hud_menu_member_name = None;
        ui.hud_menu_anchor = None;
        return Some(PartyHudMenuAction::Close);
    }

    let member = hit_party_hud_member(shell, members, local_dw_id, cursor)?;
    open_party_hud_menu(ui, &member, cursor);
    Some(PartyHudMenuAction::Opened)
}
