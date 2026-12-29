use std::sync::Arc;

use jx2_social::{PartyActionRequest, PartyMemberView, PartyPanelView, PartyRoleState};
use jx2_ui::render::append_solid_box;
use jx2_ui::{DawnUiShell, DrawList, OpenScreen, PointI, RectI, WidgetFlags};

use super::super::ui_helpers::{clipped_rect, push_text};
use super::layout::{
    clamped_nearby_scroll, draw_prompt_controls, match_prompt_click, prompt_kind_and_label,
    resolved_member_dw_id, resolved_nearby_dw_id,
};
use super::panel_legacy::{draw_legacy_party_overlay, handle_legacy_party_click};
use super::{
    is_party_panel_hash, ActivePrompt, ButtonTarget, PartyButton, PartyClickOutcome, PartyUiState,
    RowRect, BANNER_Y_OFFSET, BTN_HEIGHT, BTN_ROW1_Y_OFFSET, BTN_ROW2_Y_OFFSET, HEADER_Y_OFFSET,
    LEGACY_PARTY_PANEL_HASH, LIST_Y_OFFSET, LOOT_HEIGHT, LOOT_Y_OFFSET, MAX_VISIBLE_MEMBERS,
    MAX_VISIBLE_NEARBY, MEMBER_WIDTH, MEMBER_X_OFFSET, NEARBY_WIDTH, NEARBY_X_OFFSET,
    NOTICE_Y_OFFSET, PROMPT_ACCEPT_W, PROMPT_ACCEPT_X, PROMPT_DECLINE_W, PROMPT_DECLINE_X,
    PROMPT_HEIGHT, PROMPT_Y_OFFSET, ROW_HEIGHT,
};
fn loot_mode_label(mode: u8) -> &'static str {
    match mode {
        0 => "INDIVIDUAL",
        1 => "LEADER",
        2 => "IN ORDER",
        3 => "FREE",
        _ => "UNKNOWN",
    }
}

fn role_label(role: PartyRoleState) -> &'static str {
    match role {
        PartyRoleState::Closed => "STATUS: SOLO",
        PartyRoleState::Member => "STATUS: MEMBER",
        PartyRoleState::Leader => "STATUS: LEADER",
        PartyRoleState::Unavailable => "STATUS: UNAVAILABLE",
    }
}

fn format_member_row(member: &PartyMemberView) -> String {
    let prefix = if member.is_leader { "[L] " } else { "" };
    let online = if member.online { "[ON]" } else { "[OFF]" };
    if member.pos_x != 0 || member.pos_y != 0 {
        format!(
            "{prefix}{} {online} ({},{})",
            member.name, member.pos_x, member.pos_y
        )
    } else {
        format!("{prefix}{} {online}", member.name)
    }
}

fn list_row_rects<'a, T>(
    items: &'a [T],
    max_rows: usize,
    x_offset: i32,
    width: i32,
    root: RectI,
    panel_clip: RectI,
) -> Vec<RowRect<'a, T>> {
    items
        .iter()
        .take(max_rows)
        .enumerate()
        .filter_map(|(idx, item)| {
            let (rect, scissor) = clipped_rect(
                root,
                panel_clip,
                x_offset,
                LIST_Y_OFFSET + (idx as i32) * ROW_HEIGHT,
                width,
                ROW_HEIGHT,
            );
            (!scissor.is_empty()).then_some(RowRect {
                item,
                rect,
                scissor,
            })
        })
        .collect()
}

pub(super) fn active_prompt(
    root: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
) -> Option<ActivePrompt> {
    let (kind, label) = prompt_kind_and_label(view)?;
    let (text_rect, text_clip) =
        clipped_rect(root, panel_clip, 12, PROMPT_Y_OFFSET, 294, PROMPT_HEIGHT);
    let (accept_rect, accept_clip) = clipped_rect(
        root,
        panel_clip,
        PROMPT_ACCEPT_X,
        PROMPT_Y_OFFSET,
        PROMPT_ACCEPT_W,
        PROMPT_HEIGHT,
    );
    let (decline_rect, decline_clip) = clipped_rect(
        root,
        panel_clip,
        PROMPT_DECLINE_X,
        PROMPT_Y_OFFSET,
        PROMPT_DECLINE_W,
        PROMPT_HEIGHT,
    );
    Some(ActivePrompt {
        kind,
        label,
        text_rect,
        text_clip,
        accept_rect,
        accept_clip,
        decline_rect,
        decline_clip,
    })
}

fn push_button(
    out: &mut Vec<PartyButton>,
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
    label: String,
    target: ButtonTarget,
    active: bool,
) {
    let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
    if !scissor.is_empty() {
        out.push(PartyButton {
            label,
            target,
            active,
            rect,
            scissor,
        });
    }
}

fn push_closed_buttons(
    buttons: &mut Vec<PartyButton>,
    root: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
    trade_target: ButtonTarget,
    inspect_target: ButtonTarget,
) {
    let apply_target = match resolved_nearby_dw_id(view, ui) {
        Some(leader_dw_id) => ButtonTarget::Action(PartyActionRequest::ApplyJoin { leader_dw_id }),
        None => ButtonTarget::MissingNearby,
    };
    push_button(
        buttons,
        root,
        panel_clip,
        (12, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
        "CREATE".to_owned(),
        ButtonTarget::Action(PartyActionRequest::CreateTeam),
        false,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (122, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
        "APPLY".to_owned(),
        apply_target,
        false,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (232, BTN_ROW1_Y_OFFSET, 118, BTN_HEIGHT),
        reject_invite_label(view).to_owned(),
        ButtonTarget::Action(PartyActionRequest::SetRejectInvite {
            reject: !view.reject_invites,
        }),
        view.reject_invites,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (354, BTN_ROW1_Y_OFFSET, 94, BTN_HEIGHT),
        "INVITE TRADE".to_owned(),
        trade_target,
        false,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (12, BTN_ROW2_Y_OFFSET, 118, BTN_HEIGHT),
        "INSPECT STALL".to_owned(),
        inspect_target,
        false,
    );
}

fn reject_invite_label(view: &PartyPanelView) -> &'static str {
    if view.reject_invites {
        "REJECT INV: ON"
    } else {
        "REJECT INV: OFF"
    }
}

fn push_member_buttons(
    buttons: &mut Vec<PartyButton>,
    root: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    trade_target: ButtonTarget,
    inspect_target: ButtonTarget,
) {
    push_button(
        buttons,
        root,
        panel_clip,
        (12, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
        "LEAVE".to_owned(),
        ButtonTarget::Action(PartyActionRequest::LeaveTeam),
        false,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (122, BTN_ROW1_Y_OFFSET, 118, BTN_HEIGHT),
        reject_invite_label(view).to_owned(),
        ButtonTarget::Action(PartyActionRequest::SetRejectInvite {
            reject: !view.reject_invites,
        }),
        view.reject_invites,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (244, BTN_ROW1_Y_OFFSET, 118, BTN_HEIGHT),
        "INVITE TRADE".to_owned(),
        trade_target,
        false,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (12, BTN_ROW2_Y_OFFSET, 118, BTN_HEIGHT),
        "INSPECT STALL".to_owned(),
        inspect_target,
        false,
    );
}

fn push_leader_loot_buttons(
    buttons: &mut Vec<PartyButton>,
    root: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
) {
    for mode in 0..=3u8 {
        let x = 60 + (mode as i32) * 98;
        push_button(
            buttons,
            root,
            panel_clip,
            (x, LOOT_Y_OFFSET, 94, LOOT_HEIGHT),
            loot_mode_label(mode).to_owned(),
            ButtonTarget::Action(PartyActionRequest::SetLootMode { mode }),
            view.loot_mode == mode,
        );
    }
}

fn push_leader_manage_buttons(
    buttons: &mut Vec<PartyButton>,
    root: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
    trade_target: ButtonTarget,
    inspect_target: ButtonTarget,
) {
    let invite_target = match resolved_nearby_dw_id(view, ui) {
        Some(target_dw_id) => {
            ButtonTarget::Action(PartyActionRequest::InvitePlayer { target_dw_id })
        }
        None => ButtonTarget::MissingNearby,
    };
    let kick_target = match resolved_member_dw_id(view, ui) {
        Some(member_dw_id) => ButtonTarget::Action(PartyActionRequest::KickMember { member_dw_id }),
        None => ButtonTarget::MissingMember,
    };
    let appoint_target = match resolved_member_dw_id(view, ui) {
        Some(member_dw_id) => {
            ButtonTarget::Action(PartyActionRequest::TransferLeader { member_dw_id })
        }
        None => ButtonTarget::MissingMember,
    };

    push_button(
        buttons,
        root,
        panel_clip,
        (12, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
        "DISMISS".to_owned(),
        ButtonTarget::Action(PartyActionRequest::DismissTeam),
        false,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (122, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
        "INVITE".to_owned(),
        invite_target,
        false,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (232, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
        "KICK".to_owned(),
        kick_target,
        false,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (342, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
        "APPOINT".to_owned(),
        appoint_target,
        false,
    );

    push_button(
        buttons,
        root,
        panel_clip,
        (12, BTN_ROW2_Y_OFFSET, 108, BTN_HEIGHT),
        reject_invite_label(view).to_owned(),
        ButtonTarget::Action(PartyActionRequest::SetRejectInvite {
            reject: !view.reject_invites,
        }),
        view.reject_invites,
    );
    let flag40_label = if view.team_flag_0x40 {
        "FLAG 0x40: ON"
    } else {
        "FLAG 0x40: OFF"
    };
    push_button(
        buttons,
        root,
        panel_clip,
        (124, BTN_ROW2_Y_OFFSET, 104, BTN_HEIGHT),
        flag40_label.to_owned(),
        ButtonTarget::Action(PartyActionRequest::SetTeamFlag0x40 {
            enabled: !view.team_flag_0x40,
        }),
        view.team_flag_0x40,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (232, BTN_ROW2_Y_OFFSET, 106, BTN_HEIGHT),
        "INVITE TRADE".to_owned(),
        trade_target,
        false,
    );
    push_button(
        buttons,
        root,
        panel_clip,
        (342, BTN_ROW2_Y_OFFSET, 106, BTN_HEIGHT),
        "INSPECT STALL".to_owned(),
        inspect_target,
        false,
    );
}

fn push_leader_buttons(
    buttons: &mut Vec<PartyButton>,
    root: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
    trade_target: ButtonTarget,
    inspect_target: ButtonTarget,
) {
    push_leader_loot_buttons(buttons, root, panel_clip, view);
    push_leader_manage_buttons(
        buttons,
        root,
        panel_clip,
        view,
        ui,
        trade_target,
        inspect_target,
    );
}

fn party_buttons(
    root: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
) -> Vec<PartyButton> {
    let mut buttons = Vec::new();
    let trade_target = match resolved_nearby_dw_id(view, ui) {
        Some(target_dw_id) => ButtonTarget::InviteTrade(target_dw_id),
        None => ButtonTarget::MissingNearby,
    };
    let inspect_target = match resolved_nearby_dw_id(view, ui) {
        Some(target_dw_id) => ButtonTarget::InspectStall(target_dw_id),
        None => ButtonTarget::MissingNearby,
    };

    match view.role {
        PartyRoleState::Closed => push_closed_buttons(
            &mut buttons,
            root,
            panel_clip,
            view,
            ui,
            trade_target,
            inspect_target,
        ),
        PartyRoleState::Member => {
            push_member_buttons(
                &mut buttons,
                root,
                panel_clip,
                view,
                trade_target,
                inspect_target,
            );
        }
        PartyRoleState::Leader => push_leader_buttons(
            &mut buttons,
            root,
            panel_clip,
            view,
            ui,
            trade_target,
            inspect_target,
        ),
        PartyRoleState::Unavailable => {}
    }

    buttons
}

fn prepend_synthetic_backdrop(
    part: &mut DrawList,
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
) {
    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root_rect,
        [20, 24, 34, 224],
        [120, 130, 150, 255],
        panel_clip,
    );
    // DawnUiShell emits widget text before calling screen overlays, so prepend the background.
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;
}

fn draw_synthetic_member_list(
    part: &mut DrawList,
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
) {
    let (role_rect, role_clip) = clipped_rect(root_rect, panel_clip, 240, 8, 208, 20);
    if !role_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from(role_label(view.role)),
            [200, 220, 245],
            role_rect,
            role_clip,
        );
    }

    let (member_hdr_rect, member_hdr_clip) = clipped_rect(
        root_rect,
        panel_clip,
        MEMBER_X_OFFSET,
        HEADER_Y_OFFSET,
        MEMBER_WIDTH,
        ROW_HEIGHT,
    );
    if !member_hdr_clip.is_empty() {
        let hdr = format!("MEMBERS ({}/8)", view.members.len());
        push_text(
            part,
            screen.root,
            Arc::from(hdr.as_str()),
            [255, 216, 128],
            member_hdr_rect,
            member_hdr_clip,
        );
    }

    if view.members.is_empty() {
        let (rect, scissor) = clipped_rect(
            root_rect,
            panel_clip,
            MEMBER_X_OFFSET,
            LIST_Y_OFFSET,
            MEMBER_WIDTH,
            ROW_HEIGHT,
        );
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from("NO PARTY MEMBERS"),
                [170, 180, 196],
                rect,
                scissor,
            );
        }
    } else {
        for row in list_row_rects(
            &view.members,
            MAX_VISIBLE_MEMBERS,
            MEMBER_X_OFFSET,
            MEMBER_WIDTH,
            root_rect,
            panel_clip,
        ) {
            let is_selected = ui.selected_member_dw_id == Some(row.item.dw_id);
            let fill = if is_selected {
                [60, 72, 96, 230]
            } else {
                [30, 36, 48, 220]
            };
            append_solid_box(
                part,
                screen.root,
                row.rect,
                fill,
                [82, 92, 112, 255],
                row.scissor,
            );
            let color = if row.item.is_leader {
                [255, 232, 140]
            } else if row.item.online {
                [240, 240, 240]
            } else {
                [160, 168, 180]
            };
            let label = format_member_row(row.item);
            push_text(
                part,
                screen.root,
                Arc::from(label.as_str()),
                color,
                row.rect,
                row.scissor,
            );
        }
    }
}

fn draw_synthetic_nearby_list(
    part: &mut DrawList,
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
) {
    let (nearby_hdr_rect, nearby_hdr_clip) = clipped_rect(
        root_rect,
        panel_clip,
        NEARBY_X_OFFSET,
        HEADER_Y_OFFSET,
        NEARBY_WIDTH,
        ROW_HEIGHT,
    );
    if !nearby_hdr_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("NEARBY PLAYERS"),
            [255, 216, 128],
            nearby_hdr_rect,
            nearby_hdr_clip,
        );
    }

    if view.nearby_players.is_empty() {
        let (rect, scissor) = clipped_rect(
            root_rect,
            panel_clip,
            NEARBY_X_OFFSET,
            LIST_Y_OFFSET,
            NEARBY_WIDTH,
            ROW_HEIGHT,
        );
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from("NO NEARBY PLAYERS"),
                [170, 180, 196],
                rect,
                scissor,
            );
        }
    } else {
        let (_, nearby_start) = clamped_nearby_scroll(view, ui);
        for row in list_row_rects(
            &view.nearby_players[nearby_start..],
            MAX_VISIBLE_NEARBY,
            NEARBY_X_OFFSET,
            NEARBY_WIDTH,
            root_rect,
            panel_clip,
        ) {
            let is_selected = ui.selected_nearby_dw_id == Some(row.item.dw_id);
            let fill = if is_selected {
                [60, 72, 96, 230]
            } else {
                [30, 36, 48, 220]
            };
            append_solid_box(
                part,
                screen.root,
                row.rect,
                fill,
                [82, 92, 112, 255],
                row.scissor,
            );
            push_text(
                part,
                screen.root,
                Arc::from(row.item.name.as_str()),
                [240, 240, 240],
                row.rect,
                row.scissor,
            );
        }
    }
}

fn draw_synthetic_loot_label(
    part: &mut DrawList,
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
) {
    match view.role {
        PartyRoleState::Leader => {
            let (lbl_rect, lbl_clip) =
                clipped_rect(root_rect, panel_clip, 12, LOOT_Y_OFFSET, 44, LOOT_HEIGHT);
            if !lbl_clip.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from("LOOT:"),
                    [200, 208, 220],
                    lbl_rect,
                    lbl_clip,
                );
            }
        }
        PartyRoleState::Member => {
            let (lbl_rect, lbl_clip) =
                clipped_rect(root_rect, panel_clip, 12, LOOT_Y_OFFSET, 220, LOOT_HEIGHT);
            if !lbl_clip.is_empty() {
                let text = format!("LOOT: {}", loot_mode_label(view.loot_mode));
                push_text(
                    part,
                    screen.root,
                    Arc::from(text.as_str()),
                    [200, 208, 220],
                    lbl_rect,
                    lbl_clip,
                );
            }
        }
        PartyRoleState::Closed | PartyRoleState::Unavailable => {}
    }
}

fn draw_synthetic_buttons(
    part: &mut DrawList,
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
) {
    for btn in party_buttons(root_rect, panel_clip, view, ui) {
        let (fill, border, text_color) = if btn.active {
            ([56, 72, 98, 235], [140, 168, 210, 255], [255, 255, 255])
        } else {
            ([32, 42, 58, 230], [100, 114, 136, 255], [236, 240, 244])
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
}

fn draw_synthetic_feedback(
    part: &mut DrawList,
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
) {
    if let Some(notice) = view.last_notice.as_ref() {
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, NOTICE_Y_OFFSET, 436, 16);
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
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, BANNER_Y_OFFSET, 436, 16);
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

/// Draws the Party panel (`KUiTeamManage`) backdrop, member/nearby lists, prompts, controls, and feedback.
pub(crate) fn draw_party_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &PartyPanelView,
    ui: &PartyUiState,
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

    if screen.hash == LEGACY_PARTY_PANEL_HASH {
        draw_legacy_party_overlay(screen, part, root.absolute, panel_clip, view, ui);
        return;
    }

    prepend_synthetic_backdrop(part, screen, root.absolute, panel_clip);
    draw_synthetic_member_list(part, screen, root.absolute, panel_clip, view, ui);
    draw_synthetic_nearby_list(part, screen, root.absolute, panel_clip, view, ui);
    if let Some(prompt) = active_prompt(root.absolute, panel_clip, view) {
        draw_prompt_controls(part, screen.root, &prompt);
    }
    draw_synthetic_loot_label(part, screen, root.absolute, panel_clip, view);
    draw_synthetic_buttons(part, screen, root.absolute, panel_clip, view, ui);
    draw_synthetic_feedback(part, screen, root.absolute, panel_clip, view, ui);
}

/// Handles a left mouse click on the top-most unblocked Party panel, updating row selection or returning an intent.
pub(crate) fn handle_party_click(
    shell: &DawnUiShell,
    view: &PartyPanelView,
    cursor: PointI,
    ui: &mut PartyUiState,
) -> Option<PartyClickOutcome> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if !is_party_panel_hash(screen.hash) || !shell.accepts_input(screen.id) {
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

    if screen.hash == LEGACY_PARTY_PANEL_HASH {
        return handle_legacy_party_click(screen, panel_clip, view, cursor, ui);
    }

    if let Some(row) = list_row_rects(
        &view.members,
        MAX_VISIBLE_MEMBERS,
        MEMBER_X_OFFSET,
        MEMBER_WIDTH,
        root.absolute,
        panel_clip,
    )
    .into_iter()
    .find(|row| row.scissor.contains(cursor))
    {
        ui.selected_member_dw_id = Some(row.item.dw_id);
        ui.status_banner = None;
        return Some(PartyClickOutcome::Consumed);
    }

    let (_, nearby_start) = clamped_nearby_scroll(view, ui);
    if let Some(row) = list_row_rects(
        &view.nearby_players[nearby_start..],
        MAX_VISIBLE_NEARBY,
        NEARBY_X_OFFSET,
        NEARBY_WIDTH,
        root.absolute,
        panel_clip,
    )
    .into_iter()
    .find(|row| row.scissor.contains(cursor))
    {
        ui.selected_nearby_dw_id = Some(row.item.dw_id);
        ui.status_banner = None;
        return Some(PartyClickOutcome::Consumed);
    }

    if let Some(prompt) = active_prompt(root.absolute, panel_clip, view) {
        if let Some(outcome) = match_prompt_click(&prompt, cursor) {
            return Some(outcome);
        }
    }

    let btn = party_buttons(root.absolute, panel_clip, view, ui)
        .into_iter()
        .find(|b| b.scissor.contains(cursor))?;

    match btn.target {
        ButtonTarget::Action(req) => Some(PartyClickOutcome::Action(req)),
        ButtonTarget::InviteTrade(target_dw_id) => {
            Some(PartyClickOutcome::InviteTrade(target_dw_id))
        }
        ButtonTarget::InspectStall(target_dw_id) => {
            Some(PartyClickOutcome::InspectStall(target_dw_id))
        }
        ButtonTarget::MissingMember => {
            ui.status_banner = Some("Select a party member first".to_owned());
            Some(PartyClickOutcome::Consumed)
        }
        ButtonTarget::MissingNearby => {
            ui.status_banner = Some("Select a nearby player first".to_owned());
            Some(PartyClickOutcome::Consumed)
        }
    }
}

/// Applies mouse-wheel scrollback on the nearby players list when the Party panel is topmost.
pub(crate) fn handle_party_scroll(
    shell: &DawnUiShell,
    view: &PartyPanelView,
    cursor: PointI,
    delta_y: f32,
    ui: &mut PartyUiState,
) -> bool {
    if shell.has_modal() || delta_y == 0.0 {
        return false;
    }
    let Some(screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())
    else {
        return false;
    };
    if !is_party_panel_hash(screen.hash) || !shell.accepts_input(screen.id) {
        return false;
    }
    let max_scroll = view.nearby_players.len().saturating_sub(MAX_VISIBLE_NEARBY);
    let prev = ui.nearby_scroll.min(max_scroll);
    let steps = delta_y.round() as i32;
    if steps == 0 {
        return false;
    }
    ui.nearby_scroll = if steps > 0 {
        prev.saturating_sub(steps as usize)
    } else {
        prev.saturating_add((-steps) as usize).min(max_scroll)
    };
    ui.nearby_scroll != prev
}
