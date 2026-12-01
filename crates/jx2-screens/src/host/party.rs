use std::sync::Arc;

use jx2_social::{
    PartyActionError, PartyActionRequest, PartyMemberView, PartyPanelView, PartyRoleState,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiTextCmd,
    WidgetFlags, WidgetId,
};

pub(crate) const PARTY_PANEL_HASH: u32 = 0x4A58_350D;

const PARTY_HUD_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 4);
const MAX_VISIBLE_MEMBERS: usize = 8;
const MAX_VISIBLE_NEARBY: usize = 8;
const ROW_HEIGHT: i32 = 16;

const HEADER_Y_OFFSET: i32 = 34;
const LIST_Y_OFFSET: i32 = 52;
const MEMBER_X_OFFSET: i32 = 12;
const MEMBER_WIDTH: i32 = 216;
const NEARBY_X_OFFSET: i32 = 240;
const NEARBY_WIDTH: i32 = 208;

const PROMPT_Y_OFFSET: i32 = 184;
const PROMPT_HEIGHT: i32 = 22;
const PROMPT_ACCEPT_X: i32 = 312;
const PROMPT_ACCEPT_W: i32 = 64;
const PROMPT_DECLINE_X: i32 = 382;
const PROMPT_DECLINE_W: i32 = 66;

const LOOT_Y_OFFSET: i32 = 214;
const LOOT_HEIGHT: i32 = 22;

const BTN_ROW1_Y_OFFSET: i32 = 242;
const BTN_ROW2_Y_OFFSET: i32 = 272;
const BTN_HEIGHT: i32 = 24;

const NOTICE_Y_OFFSET: i32 = 302;
const BANNER_Y_OFFSET: i32 = 318;

const PARTY_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=160\n\
Top=64\n\
Width=460\n\
Height=340\n\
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
$Text=PARTY\n";

/// Builds the layout document for the `KUiTeamManage` Party panel (`P` hotkey).
pub(crate) fn party_panel_layout() -> LayoutDoc {
    parse_layout(PARTY_PANEL_INI, PARTY_PANEL_HASH)
}

#[derive(Debug, Default)]
pub(crate) struct PartyUiState {
    pub selected_member_dw_id: Option<u32>,
    pub selected_nearby_dw_id: Option<u32>,
    pub status_banner: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PartyClickOutcome {
    Consumed,
    Action(PartyActionRequest),
    InviteTrade(u32),
    InspectStall(u32),
}

enum ButtonTarget {
    Action(PartyActionRequest),
    InviteTrade(u32),
    InspectStall(u32),
    MissingMember,
    MissingNearby,
}

struct PartyButton {
    label: String,
    target: ButtonTarget,
    active: bool,
    rect: RectI,
    scissor: RectI,
}

struct RowRect<'a, T> {
    item: &'a T,
    rect: RectI,
    scissor: RectI,
}

enum PromptKind {
    Invite(u32),
    Apply(u32),
}

struct ActivePrompt {
    kind: PromptKind,
    label: String,
    accept_rect: RectI,
    accept_clip: RectI,
    decline_rect: RectI,
    decline_clip: RectI,
}

/// Formats a client-side party action error into a user-visible status banner.
pub(crate) fn format_party_error(err: PartyActionError) -> String {
    match err {
        PartyActionError::Disconnected => "Disconnected: cannot send party command".to_owned(),
        PartyActionError::RosterUnavailable => "Party roster unavailable".to_owned(),
        PartyActionError::CreateBlocked => "Cannot create party here".to_owned(),
        PartyActionError::NotLeader => "Only the party leader can do that".to_owned(),
        PartyActionError::NotInParty => "Not currently in a party".to_owned(),
        PartyActionError::AlreadyInParty => "Already in a party".to_owned(),
        PartyActionError::InvalidTarget => "Invalid party target".to_owned(),
        PartyActionError::InvalidLootMode => "Invalid loot mode".to_owned(),
    }
}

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

fn resolved_member_dw_id(view: &PartyPanelView, ui: &PartyUiState) -> Option<u32> {
    ui.selected_member_dw_id
        .filter(|id| view.members.iter().any(|m| m.dw_id == *id))
}

fn resolved_nearby_dw_id(view: &PartyPanelView, ui: &PartyUiState) -> Option<u32> {
    ui.selected_nearby_dw_id
        .filter(|id| view.nearby_players.iter().any(|p| p.dw_id == *id))
}

fn clipped_rect(root: RectI, panel_clip: RectI, x: i32, y: i32, w: i32, h: i32) -> (RectI, RectI) {
    let rect = RectI::new(root.x + x, root.y + y, w, h);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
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

fn active_prompt(root: RectI, panel_clip: RectI, view: &PartyPanelView) -> Option<ActivePrompt> {
    let (kind, label) = if view.role == PartyRoleState::Leader {
        let p = view.pending_applies.first()?;
        (PromptKind::Apply(p.dw_id), format!("APPLY: {}", p.name))
    } else if view.role == PartyRoleState::Closed {
        let p = view.pending_invites.first()?;
        (PromptKind::Invite(p.dw_id), format!("INVITE: {}", p.name))
    } else {
        return None;
    };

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

fn party_buttons(
    root: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
) -> Vec<PartyButton> {
    let mut buttons = Vec::new();
    let reject_label = if view.reject_invites {
        "REJECT INV: ON"
    } else {
        "REJECT INV: OFF"
    };

    let trade_target = match resolved_nearby_dw_id(view, ui) {
        Some(target_dw_id) => ButtonTarget::InviteTrade(target_dw_id),
        None => ButtonTarget::MissingNearby,
    };
    let inspect_target = match resolved_nearby_dw_id(view, ui) {
        Some(target_dw_id) => ButtonTarget::InspectStall(target_dw_id),
        None => ButtonTarget::MissingNearby,
    };

    match view.role {
        PartyRoleState::Closed => {
            let apply_target = match resolved_nearby_dw_id(view, ui) {
                Some(leader_dw_id) => {
                    ButtonTarget::Action(PartyActionRequest::ApplyJoin { leader_dw_id })
                }
                None => ButtonTarget::MissingNearby,
            };
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (12, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
                "CREATE".to_owned(),
                ButtonTarget::Action(PartyActionRequest::CreateTeam),
                false,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (122, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
                "APPLY".to_owned(),
                apply_target,
                false,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (232, BTN_ROW1_Y_OFFSET, 118, BTN_HEIGHT),
                reject_label.to_owned(),
                ButtonTarget::Action(PartyActionRequest::SetRejectInvite {
                    reject: !view.reject_invites,
                }),
                view.reject_invites,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (354, BTN_ROW1_Y_OFFSET, 94, BTN_HEIGHT),
                "INVITE TRADE".to_owned(),
                trade_target,
                false,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (12, BTN_ROW2_Y_OFFSET, 118, BTN_HEIGHT),
                "INSPECT STALL".to_owned(),
                inspect_target,
                false,
            );
        }
        PartyRoleState::Member => {
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (12, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
                "LEAVE".to_owned(),
                ButtonTarget::Action(PartyActionRequest::LeaveTeam),
                false,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (122, BTN_ROW1_Y_OFFSET, 118, BTN_HEIGHT),
                reject_label.to_owned(),
                ButtonTarget::Action(PartyActionRequest::SetRejectInvite {
                    reject: !view.reject_invites,
                }),
                view.reject_invites,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (244, BTN_ROW1_Y_OFFSET, 118, BTN_HEIGHT),
                "INVITE TRADE".to_owned(),
                trade_target,
                false,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (12, BTN_ROW2_Y_OFFSET, 118, BTN_HEIGHT),
                "INSPECT STALL".to_owned(),
                inspect_target,
                false,
            );
        }
        PartyRoleState::Leader => {
            for mode in 0..=3u8 {
                let x = 60 + (mode as i32) * 98;
                push_button(
                    &mut buttons,
                    root,
                    panel_clip,
                    (x, LOOT_Y_OFFSET, 94, LOOT_HEIGHT),
                    loot_mode_label(mode).to_owned(),
                    ButtonTarget::Action(PartyActionRequest::SetLootMode { mode }),
                    view.loot_mode == mode,
                );
            }

            let invite_target = match resolved_nearby_dw_id(view, ui) {
                Some(target_dw_id) => {
                    ButtonTarget::Action(PartyActionRequest::InvitePlayer { target_dw_id })
                }
                None => ButtonTarget::MissingNearby,
            };
            let kick_target = match resolved_member_dw_id(view, ui) {
                Some(member_dw_id) => {
                    ButtonTarget::Action(PartyActionRequest::KickMember { member_dw_id })
                }
                None => ButtonTarget::MissingMember,
            };
            let appoint_target = match resolved_member_dw_id(view, ui) {
                Some(member_dw_id) => {
                    ButtonTarget::Action(PartyActionRequest::TransferLeader { member_dw_id })
                }
                None => ButtonTarget::MissingMember,
            };

            push_button(
                &mut buttons,
                root,
                panel_clip,
                (12, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
                "DISMISS".to_owned(),
                ButtonTarget::Action(PartyActionRequest::DismissTeam),
                false,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (122, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
                "INVITE".to_owned(),
                invite_target,
                false,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (232, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
                "KICK".to_owned(),
                kick_target,
                false,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (342, BTN_ROW1_Y_OFFSET, 106, BTN_HEIGHT),
                "APPOINT".to_owned(),
                appoint_target,
                false,
            );

            push_button(
                &mut buttons,
                root,
                panel_clip,
                (12, BTN_ROW2_Y_OFFSET, 108, BTN_HEIGHT),
                reject_label.to_owned(),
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
                &mut buttons,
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
                &mut buttons,
                root,
                panel_clip,
                (232, BTN_ROW2_Y_OFFSET, 106, BTN_HEIGHT),
                "INVITE TRADE".to_owned(),
                trade_target,
                false,
            );
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (342, BTN_ROW2_Y_OFFSET, 106, BTN_HEIGHT),
                "INSPECT STALL".to_owned(),
                inspect_target,
                false,
            );
        }
        PartyRoleState::Unavailable => {}
    }

    buttons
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

pub(crate) fn draw_party_hud(viewport: (i32, i32), members: &[PartyMemberView]) -> DrawList {
    let mut list = DrawList::default();
    let members = &members[..members.len().min(MAX_VISIBLE_MEMBERS)];
    if members.is_empty() {
        return list;
    }

    let panel = RectI::new(16, 44, 216, 12 + members.len() as i32 * ROW_HEIGHT);
    let panel_clip = panel.intersect(&RectI::new(0, 0, viewport.0, viewport.1));
    if panel_clip.is_empty() {
        return list;
    }

    append_solid_box(
        &mut list,
        PARTY_HUD_DRAW_TAG,
        panel_clip,
        [24, 28, 40, 230],
        [81, 102, 128, 255],
        panel_clip,
    );
    for (index, member) in members.iter().enumerate() {
        let row = RectI::new(
            panel.x + 6,
            panel.y + 6 + index as i32 * ROW_HEIGHT,
            204,
            ROW_HEIGHT,
        );
        let scissor = row.intersect(&panel_clip);
        if scissor.is_empty() {
            continue;
        }

        let leader = if member.is_leader { " [Leader]" } else { "" };
        let (status, color) = if member.online {
            ("[Online]", [240, 244, 250])
        } else {
            ("[Offline]", [165, 178, 192])
        };
        push_text(
            &mut list,
            PARTY_HUD_DRAW_TAG,
            format!("{}{leader} {status}", member.name).into(),
            color,
            row,
            scissor,
        );
    }
    list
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

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root.absolute,
        [20, 24, 34, 224],
        [120, 130, 150, 255],
        panel_clip,
    );
    // DawnUiShell emits widget text before calling screen overlays, so prepend the background.
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let (role_rect, role_clip) = clipped_rect(root.absolute, panel_clip, 240, 8, 208, 20);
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
        root.absolute,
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
            root.absolute,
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
            root.absolute,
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

    let (nearby_hdr_rect, nearby_hdr_clip) = clipped_rect(
        root.absolute,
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
            root.absolute,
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
        for row in list_row_rects(
            &view.nearby_players,
            MAX_VISIBLE_NEARBY,
            NEARBY_X_OFFSET,
            NEARBY_WIDTH,
            root.absolute,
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

    if let Some(prompt) = active_prompt(root.absolute, panel_clip, view) {
        let (text_rect, text_clip) = clipped_rect(
            root.absolute,
            panel_clip,
            12,
            PROMPT_Y_OFFSET,
            294,
            PROMPT_HEIGHT,
        );
        if !text_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                text_rect,
                [36, 44, 60, 230],
                [112, 140, 180, 255],
                text_clip,
            );
            push_text(
                part,
                screen.root,
                Arc::from(prompt.label.as_str()),
                [255, 224, 140],
                text_rect,
                text_clip,
            );
        }
        if !prompt.accept_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                prompt.accept_rect,
                [34, 74, 48, 235],
                [100, 176, 120, 255],
                prompt.accept_clip,
            );
            push_text(
                part,
                screen.root,
                Arc::from("ACCEPT"),
                [240, 255, 240],
                prompt.accept_rect,
                prompt.accept_clip,
            );
        }
        if !prompt.decline_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                prompt.decline_rect,
                [76, 36, 36, 235],
                [176, 100, 100, 255],
                prompt.decline_clip,
            );
            push_text(
                part,
                screen.root,
                Arc::from("DECLINE"),
                [255, 230, 230],
                prompt.decline_rect,
                prompt.decline_clip,
            );
        }
    }

    match view.role {
        PartyRoleState::Leader => {
            let (lbl_rect, lbl_clip) = clipped_rect(
                root.absolute,
                panel_clip,
                12,
                LOOT_Y_OFFSET,
                44,
                LOOT_HEIGHT,
            );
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
            let (lbl_rect, lbl_clip) = clipped_rect(
                root.absolute,
                panel_clip,
                12,
                LOOT_Y_OFFSET,
                220,
                LOOT_HEIGHT,
            );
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

    for btn in party_buttons(root.absolute, panel_clip, view, ui) {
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

    if let Some(notice) = view.last_notice.as_ref() {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 12, NOTICE_Y_OFFSET, 436, 16);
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
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 12, BANNER_Y_OFFSET, 436, 16);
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
    if screen.hash != PARTY_PANEL_HASH || !shell.accepts_input(screen.id) {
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

    if let Some(row) = list_row_rects(
        &view.nearby_players,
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
        let accept = if !prompt.accept_clip.is_empty() && prompt.accept_clip.contains(cursor) {
            Some(true)
        } else if !prompt.decline_clip.is_empty() && prompt.decline_clip.contains(cursor) {
            Some(false)
        } else {
            None
        };
        if let Some(accept) = accept {
            let req = match prompt.kind {
                PromptKind::Invite(inviter_dw_id) => PartyActionRequest::ReplyInvite {
                    inviter_dw_id,
                    accept,
                },
                PromptKind::Apply(applicant_dw_id) => PartyActionRequest::ReplyApply {
                    applicant_dw_id,
                    accept,
                },
            };
            return Some(PartyClickOutcome::Action(req));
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
