use std::sync::Arc;

use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use jx2_social::{
    PartyActionError, PartyActionRequest, PartyMemberView, PartyPanelView, PartyRoleState,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    SpriteKey, UiQuad, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

pub(crate) const PARTY_PANEL_HASH: u32 = 0x4A58_350D;
pub const LEGACY_PARTY_PANEL_HASH: u32 = 0xff78_f807;
pub const LEGACY_PARTY_HUD_HASH: u32 = 0x0fd3_76e4;
pub(crate) const SCRIPT_PARTY_CLOSE: &str = "PartyClose()";

const LEGACY_HUD_FLAG_SPR_HASH: u32 = 0x21e0_5fac;
const LEGACY_HUD_IMAGE_BACK_SPR_HASH: u32 = 0x7aa8_b025;
const LEGACY_MANAGE_FLAG_SPR_HASH: u32 = 0xd7c4_6126;

pub(crate) const fn is_party_panel_hash(hash: u32) -> bool {
    matches!(hash, PARTY_PANEL_HASH | LEGACY_PARTY_PANEL_HASH)
}

const PARTY_HUD_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 4);
pub const PARTY_HUD_TOOLTIP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 9);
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

/// Normalizes `0xff78f807` (`KUiTeamManage`), overriding `ListMember`/`ListNearby` from `WndText` to `WndList`.
pub(crate) fn prepare_legacy_party_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_PARTY_PANEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("ListMember")
            || sec.name.eq_ignore_ascii_case("ListNearby")
        {
            sec.class = WndClass::WndList;
            sec.explicit.insert("._WndType", RawValue::text("WndList"));
        } else if sec.name.eq_ignore_ascii_case("TxtTeamMemberListLabel")
            || sec.name.eq_ignore_ascii_case("TxtNearbyPlayerListLabel")
            || sec.name.eq_ignore_ascii_case("TxtLootType")
        {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

/// Normalizes `0x0fd376e4` (`KUiTeamOverview` Party HUD, `typed == 0` loaded directly).
pub(crate) fn prepare_legacy_party_hud_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_PARTY_HUD_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        sec.explicit.insert("Penetrable", RawValue::text("1"));
    }
    doc
}

/// Binds interactive widgets on `0xff78f807` and `0x0fd376e4` and strips missing sprites.
pub(crate) fn bind_legacy_party_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash == LEGACY_PARTY_PANEL_HASH {
        if let Some(w) = screen.tree.widget_mut(screen.root) {
            if w.class == WndClass::WndWindow {
                w.class = WndClass::WndImage;
            }
            w.flags.remove(WidgetFlags::DUMMY);
        }
        for list_name in ["ListMember", "ListNearby"] {
            if let Some(id) = screen.tree.find(list_name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.class = WndClass::WndList;
                    w.flags.insert(WidgetFlags::INTERACTIVE);
                    w.flags.remove(WidgetFlags::DUMMY);
                }
            }
        }
        set_widget_button(screen, "BtnCancel", Some(SCRIPT_PARTY_CLOSE));
        for btn in [
            "BtnBuildTeam",
            "BtnInvite",
            "BtnApplyJoin",
            "BtnKick",
            "BtnAppoint",
            "BtnRefresh",
            "BtnDismiss",
            "BtnLeave",
            "BtnRejectBuildTeam",
            "BtnGoodsIndividual",
            "BtnGoodsShare",
            "BtnGoodsLeader",
            "BtnGoodsInOrder",
            "ScrollUp",
            "ScrollDown",
            "ScrollNearby_Btn",
            "BtnHelp",
        ] {
            set_widget_button(screen, btn, None);
        }
        for btn in [
            "BtnBuildTeam",
            "BtnInvite",
            "BtnApplyJoin",
            "BtnKick",
            "BtnAppoint",
            "BtnRefresh",
            "BtnDismiss",
            "BtnLeave",
        ] {
            crate::host::trade::ensure_button_idle_frame(screen, btn);
        }
        for i in 0..8 {
            hide_widget(screen, &format!("ImgPlayerFlag{i}"));
        }
        strip_missing_sprites(screen, sprite_exists);
    } else if screen.hash == LEGACY_PARTY_HUD_HASH {
        let all_ids: Vec<WidgetId> = screen.tree.arena().iter().map(|w| w.id).collect();
        for id in all_ids {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.insert(WidgetFlags::PENETRABLE);
            }
        }
        for i in 1..=7 {
            hide_widget(screen, &format!("Flag{i}"));
            if let Some(id) = screen.tree.find(&format!("Name{i}")) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("$Text", RawValue::text(""));
                }
            }
        }
        let mut sprite_exists = sprite_exists;
        if let Some(id) = screen.tree.find("ImageBack") {
            let valid = screen
                .tree
                .widget(id)
                .and_then(|w| w.props.get_bytes("Name"))
                .filter(|b| !b.is_empty())
                .is_some_and(|b| sprite_exists(jx2_vfs::hash_bytes(b)));
            if !valid {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("Name", RawValue::text(""));
                }
            }
        }
        if let Some(id) = screen.tree.find("ImgList") {
            let keys: Vec<String> = screen
                .tree
                .widget(id)
                .map(|w| {
                    w.props
                        .iter()
                        .filter(|p| p.key.starts_with("Image_") && !p.value.as_bytes().is_empty())
                        .filter(|p| !sprite_exists(jx2_vfs::hash_bytes(p.value.as_bytes())))
                        .map(|p| p.key.to_string())
                        .collect()
                })
                .unwrap_or_default();
            if let Some(w) = screen.tree.widget_mut(id) {
                for key in keys {
                    w.props.insert(key, RawValue::text(""));
                }
            }
        }
        strip_missing_sprites(screen, sprite_exists);
    }
}

fn set_widget_visible(screen: &mut OpenScreen, name: &str, visible: bool) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.set(WidgetFlags::HIDDEN, !visible);
        }
    }
}

/// Synchronizes role-gated button visibility and checked states on `0xff78f807`.
pub(crate) fn sync_legacy_party_widgets(shell: &mut DawnUiShell, view: &PartyPanelView) {
    let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
    else {
        return;
    };
    let (show_build, show_apply, show_invite, show_kick, show_appoint, show_dismiss, show_leave) =
        match view.role {
            PartyRoleState::Closed => (true, true, false, false, false, false, false),
            PartyRoleState::Member => (false, false, false, false, false, false, true),
            PartyRoleState::Leader => (false, false, true, true, true, true, false),
            PartyRoleState::Unavailable => (false, false, false, false, false, false, false),
        };
    set_widget_visible(screen, "BtnBuildTeam", show_build);
    set_widget_visible(screen, "BtnApplyJoin", show_apply);
    set_widget_visible(screen, "BtnInvite", show_invite);
    set_widget_visible(screen, "BtnKick", show_kick);
    set_widget_visible(screen, "BtnAppoint", show_appoint);
    set_widget_visible(screen, "BtnDismiss", show_dismiss);
    set_widget_visible(screen, "BtnLeave", show_leave);

    if let Some(id) = screen.tree.find("BtnRejectBuildTeam") {
        screen.set_button_checked(id, view.reject_invites);
    }
    crate::host::trade::set_widget_enabled(
        screen,
        "BtnRejectBuildTeam",
        view.role != PartyRoleState::Unavailable,
    );
    let is_leader = view.role == PartyRoleState::Leader;
    for (name, mode) in [
        ("BtnGoodsIndividual", 0u8),
        ("BtnGoodsLeader", 1u8),
        ("BtnGoodsInOrder", 2u8),
        ("BtnGoodsShare", 3u8),
    ] {
        crate::host::trade::set_widget_enabled(screen, name, is_leader);
        if let Some(id) = screen.tree.find(name) {
            screen.set_button_checked(id, view.loot_mode == mode);
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct PartyUiState {
    pub selected_member_dw_id: Option<u32>,
    pub selected_nearby_dw_id: Option<u32>,
    pub status_banner: Option<String>,
    // TODO(FEAT-23-STAGE2): wire KUiTeamOverview click-menu & handle_party_scroll into host.rs.
    pub nearby_scroll: usize,
    pub help_open: bool,
    #[allow(dead_code)]
    pub hud_menu_member_dw_id: Option<u32>,
    #[allow(dead_code)]
    pub hud_menu_member_name: Option<String>,
    #[allow(dead_code)]
    pub hud_menu_anchor: Option<PointI>,
}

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
    text_rect: RectI,
    text_clip: RectI,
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

fn prompt_kind_and_label(view: &PartyPanelView) -> Option<(PromptKind, String)> {
    if view.role == PartyRoleState::Leader {
        let p = view.pending_applies.first()?;
        Some((PromptKind::Apply(p.dw_id), format!("APPLY: {}", p.name)))
    } else if view.role == PartyRoleState::Closed {
        let p = view.pending_invites.first()?;
        Some((PromptKind::Invite(p.dw_id), format!("INVITE: {}", p.name)))
    } else {
        None
    }
}

fn active_prompt(root: RectI, panel_clip: RectI, view: &PartyPanelView) -> Option<ActivePrompt> {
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

fn legacy_active_prompt(
    root: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
) -> Option<ActivePrompt> {
    let (kind, label) = prompt_kind_and_label(view)?;
    // Closed mode leaves ListMember empty; Leader mode leaves the bottom-left below BtnRefresh empty.
    let (text_geom, accept_geom, decline_geom) = match kind {
        PromptKind::Invite(_) => ((148, 150, 130, 18), (148, 170, 62, 20), (214, 170, 62, 20)),
        PromptKind::Apply(_) => ((10, 331, 152, 18), (10, 351, 72, 20), (86, 351, 72, 20)),
    };
    let (text_rect, text_clip) = clipped_rect(
        root,
        panel_clip,
        text_geom.0,
        text_geom.1,
        text_geom.2,
        text_geom.3,
    );
    let (accept_rect, accept_clip) = clipped_rect(
        root,
        panel_clip,
        accept_geom.0,
        accept_geom.1,
        accept_geom.2,
        accept_geom.3,
    );
    let (decline_rect, decline_clip) = clipped_rect(
        root,
        panel_clip,
        decline_geom.0,
        decline_geom.1,
        decline_geom.2,
        decline_geom.3,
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

fn draw_prompt_controls(part: &mut DrawList, widget: WidgetId, prompt: &ActivePrompt) {
    if !prompt.text_clip.is_empty() {
        append_solid_box(
            part,
            widget,
            prompt.text_rect,
            [36, 44, 60, 230],
            [112, 140, 180, 255],
            prompt.text_clip,
        );
        push_text(
            part,
            widget,
            Arc::from(prompt.label.as_str()),
            [255, 224, 140],
            prompt.text_rect,
            prompt.text_clip,
        );
    }
    if !prompt.accept_clip.is_empty() {
        append_solid_box(
            part,
            widget,
            prompt.accept_rect,
            [34, 74, 48, 235],
            [100, 176, 120, 255],
            prompt.accept_clip,
        );
        push_text(
            part,
            widget,
            Arc::from("ACCEPT"),
            [240, 255, 240],
            prompt.accept_rect,
            prompt.accept_clip,
        );
    }
    if !prompt.decline_clip.is_empty() {
        append_solid_box(
            part,
            widget,
            prompt.decline_rect,
            [76, 36, 36, 235],
            [176, 100, 100, 255],
            prompt.decline_clip,
        );
        push_text(
            part,
            widget,
            Arc::from("DECLINE"),
            [255, 230, 230],
            prompt.decline_rect,
            prompt.decline_clip,
        );
    }
}

fn match_prompt_click(prompt: &ActivePrompt, cursor: PointI) -> Option<PartyClickOutcome> {
    let accept = if !prompt.accept_clip.is_empty() && prompt.accept_clip.contains(cursor) {
        Some(true)
    } else if !prompt.decline_clip.is_empty() && prompt.decline_clip.contains(cursor) {
        Some(false)
    } else {
        None
    }?;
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
    Some(PartyClickOutcome::Action(req))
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

fn legacy_hud_image_back_hash(screen: &OpenScreen) -> Option<u32> {
    if let Some(id) = screen.tree.find("ImageBack") {
        let bytes = screen.tree.widget(id)?.props.get_bytes("Name")?;
        return (!bytes.is_empty()).then(|| jx2_vfs::hash_bytes(bytes));
    }
    Some(LEGACY_HUD_IMAGE_BACK_SPR_HASH)
}

fn legacy_hud_route_hash(screen: &OpenScreen, route: u8) -> Option<u32> {
    let img_list = screen
        .tree
        .find("ImgList")
        .and_then(|id| screen.tree.widget(id))?;
    let key = format!("Image_{route}");
    let bytes = img_list
        .props
        .get_bytes(&key)
        .filter(|b| !b.is_empty())
        .or_else(|| {
            img_list
                .props
                .get_bytes("Image_0")
                .filter(|b| !b.is_empty())
        })?;
    Some(jx2_vfs::hash_bytes(bytes))
}

/// Computes filled bar width in pixels for a 0..=15 vital step (`0x0067d0b0`).
pub(crate) const fn team_vital_fill_width(step: u8, full_width: u32) -> u32 {
    let clamped = if step > 15 { 15 } else { step as u32 };
    (clamped * full_width) / 15
}

fn ordered_party_hud_members<'a>(
    members: &'a [PartyMemberView],
    local_dw_id: Option<u32>,
) -> Vec<&'a PartyMemberView> {
    let mut filtered: Vec<&'a PartyMemberView> = members
        .iter()
        .filter(|m| local_dw_id != Some(m.dw_id))
        .collect();
    filtered.sort_by_key(|m| !m.is_leader);
    filtered.truncate(7);
    filtered
}

fn legacy_hud_panel_clip(
    screen: &OpenScreen,
    viewport: (i32, i32),
) -> Option<(RectI, RectI, RectI)> {
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    (!panel_clip.is_empty()).then_some((root.absolute, viewport_rect, panel_clip))
}

fn legacy_hud_role_rect(screen: &OpenScreen, root_abs: RectI, idx: usize) -> RectI {
    screen
        .tree
        .find(&format!("imgRole{}", idx + 1))
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
        .unwrap_or_else(|| RectI::new(root_abs.x, root_abs.y + 6 + (idx as i32) * 32, 97, 26))
}

fn push_solid_rect(
    part: &mut DrawList,
    widget: WidgetId,
    rect: RectI,
    tint: [u8; 4],
    scissor: RectI,
) {
    if rect.is_empty() || rect.intersect(&scissor).is_empty() {
        return;
    }
    part.items.push(DrawItem::Quad(UiQuad {
        widget,
        key: SpriteKey::SOLID,
        dst: rect,
        src: None,
        stretch: true,
        tint,
        scissor,
    }));
    part.stats.quads += 1;
}

fn party_route_label(route: u8) -> &'static str {
    match route {
        2 => "Thiếu Lâm Tục Gia",
        3 => "Thiếu Lâm Thiền Tông",
        4 => "Thiếu Lâm Vũ Tông",
        6 => "Đường Môn",
        8 => "Nga My Phật Gia",
        9 => "Nga My Tục Gia",
        11 => "Cái Bang Tịnh Y",
        12 => "Cái Bang Ô Y",
        14 => "Võ Đang Đạo Gia",
        15 => "Võ Đang Tục Gia",
        17 => "Dương Môn Thương Kỵ",
        18 => "Dương Môn Cung Kỵ",
        20 => "Ngũ Độc Tà Hiệp",
        21 => "Ngũ Độc Cổ Sư",
        23 => "Côn Lôn Thiên Sư",
        25 => "Minh Giáo Thánh Chiến",
        26 => "Minh Giáo Trận Binh",
        27 => "Minh Giáo Huyết Nhân",
        29 => "Thúy Yên Vũ Tiên",
        30 => "Thúy Yên Linh Nữ",
        31 => "Đường Môn Nhậm Hiệp",
        32 => "Côn Lôn Kiếm Tôn",
        _ => "Vô Môn Phái",
    }
}

fn draw_party_hud_tooltip(
    part: &mut DrawList,
    viewport_rect: RectI,
    cursor: PointI,
    member: &PartyMemberView,
) {
    let route_line = party_route_label(member.route);
    let status_line = match (member.level, member.online) {
        (Some(lv), true) => format!("Lv.{lv} (Online)"),
        (Some(lv), false) => format!("Lv.{lv} (Offline)"),
        (None, true) => "Online".to_owned(),
        (None, false) => "Offline".to_owned(),
    };
    let lines: [(&str, [u8; 3]); 3] = [
        (member.name.as_str(), [120, 240, 120]),
        (route_line, [255, 224, 96]),
        (
            status_line.as_str(),
            if member.online {
                [255, 224, 96]
            } else {
                [165, 178, 192]
            },
        ),
    ];
    let max_chars = lines
        .iter()
        .map(|(text, _)| text.chars().count())
        .max()
        .unwrap_or(0);
    let pad_x = 8;
    let pad_y = 4;
    let line_h = 14;
    let width = ((max_chars as i32) * 7 + pad_x * 2)
        .max(140)
        .min(viewport_rect.width)
        .max(1);
    let height = ((lines.len() as i32) * line_h + pad_y * 2)
        .min(viewport_rect.height)
        .max(1);
    let x = (cursor.x + 12)
        .min(viewport_rect.x + viewport_rect.width - width)
        .max(viewport_rect.x);
    let y = (cursor.y + 12)
        .min(viewport_rect.y + viewport_rect.height - height)
        .max(viewport_rect.y);
    let rect = RectI::new(x, y, width, height);
    let scissor = rect.intersect(&viewport_rect);
    if scissor.is_empty() {
        return;
    }
    append_solid_box(
        part,
        PARTY_HUD_TOOLTIP_DRAW_TAG,
        rect,
        [18, 20, 28, 235],
        [180, 156, 72, 255],
        scissor,
    );
    let text_w = (rect.width - pad_x * 2).max(0);
    for (row_idx, (text, color)) in lines.iter().enumerate() {
        let row_rect = RectI::new(
            rect.x + pad_x,
            rect.y + pad_y + (row_idx as i32) * line_h,
            text_w,
            line_h,
        );
        let row_clip = row_rect.intersect(&scissor);
        if !row_clip.is_empty() {
            push_text(
                part,
                PARTY_HUD_TOOLTIP_DRAW_TAG,
                Arc::from(*text),
                *color,
                row_rect,
                row_clip,
            );
        }
    }
}

/// Hit-tests `0x0fd376e4` teammate slots `[imgRole1..7]` under non-self leader-first ordering.
pub(crate) fn hit_party_hud_member(
    shell: &DawnUiShell,
    members: &[PartyMemberView],
    local_dw_id: Option<u32>,
    cursor: PointI,
) -> Option<PartyMemberView> {
    if shell.is_input_consumed_at(cursor) {
        return None;
    }
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)?;
    if !shell.accepts_input(screen.id) {
        return None;
    }
    let (root_abs, _, panel_clip) = legacy_hud_panel_clip(screen, shell.viewport())?;
    if !panel_clip.contains(cursor) {
        return None;
    }
    for (idx, member) in ordered_party_hud_members(members, local_dw_id)
        .into_iter()
        .enumerate()
    {
        let role_clip = legacy_hud_role_rect(screen, root_abs, idx).intersect(&panel_clip);
        if role_clip.contains(cursor) {
            return Some((*member).clone());
        }
    }
    None
}

/// Draws the hovered `KUiTeamOverview` `[MateTips]` tooltip topmost when `cursor` hits a teammate slot.
pub(crate) fn draw_party_hud_tooltip_overlay(
    shell: &DawnUiShell,
    list: &mut DrawList,
    viewport: (i32, i32),
    members: &[PartyMemberView],
    local_dw_id: Option<u32>,
    cursor: PointI,
) {
    if shell.has_modal() {
        return;
    }
    let Some(member) = hit_party_hud_member(shell, members, local_dw_id, cursor) else {
        return;
    };
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    draw_party_hud_tooltip(list, viewport_rect, cursor, &member);
}

/// Draws the legacy `0x0fd376e4` (`KUiTeamOverview`) Party HUD overlay from `party_hud_members()`.
pub(crate) fn draw_legacy_party_hud_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    members: &[PartyMemberView],
    local_dw_id: Option<u32>,
) {
    let ordered = ordered_party_hud_members(members, local_dw_id);
    if ordered.is_empty() {
        return;
    }
    let Some((root_abs, _, panel_clip)) = legacy_hud_panel_clip(screen, viewport) else {
        return;
    };

    let back_hash = legacy_hud_image_back_hash(screen);
    let head_base = screen
        .tree
        .find("HeadImgPos")
        .and_then(|id| screen.tree.widget(id))
        .map(|w| {
            RectI::new(
                w.local.x,
                w.local.y,
                w.local.width.max(24),
                w.local.height.max(24),
            )
        })
        .unwrap_or_else(|| RectI::new(0, 2, 25, 25));

    for (idx, member) in ordered.into_iter().enumerate() {
        let slot = idx + 1;
        let role_rect = legacy_hud_role_rect(screen, root_abs, idx);
        let role_clip = role_rect.intersect(&panel_clip);
        if !role_clip.is_empty() {
            if let Some(hash) = back_hash {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: screen.root,
                    key: SpriteKey::new(hash, 0),
                    dst: role_rect,
                    src: None,
                    stretch: false,
                    tint: [255, 255, 255, 255],
                    scissor: panel_clip,
                }));
                part.stats.quads += 1;
            } else {
                append_solid_box(
                    part,
                    screen.root,
                    role_rect,
                    [20, 26, 38, 185],
                    [80, 96, 120, 220],
                    role_clip,
                );
            }
        }
        if let Some(route_hash) = legacy_hud_route_hash(screen, member.route) {
            let head_rect = RectI::new(
                root_abs.x + head_base.x,
                root_abs.y + head_base.y + (idx as i32) * 32,
                head_base.width,
                head_base.height,
            );
            let head_clip = head_rect.intersect(&panel_clip);
            if !head_clip.is_empty() {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: screen.root,
                    key: SpriteKey::new(route_hash, 0),
                    dst: head_rect,
                    src: None,
                    stretch: false,
                    tint: [255, 255, 255, 255],
                    scissor: head_clip,
                }));
                part.stats.quads += 1;
            }
        }
        if member.is_leader {
            let flag_rect = screen
                .tree
                .find(&format!("Flag{slot}"))
                .and_then(|id| screen.tree.widget(id))
                .map(|w| w.absolute)
                .unwrap_or_else(|| {
                    RectI::new(root_abs.x + 15, root_abs.y + 3 + (idx as i32) * 32, 13, 17)
                });
            let flag_clip = flag_rect.intersect(&panel_clip);
            if !flag_clip.is_empty() {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: screen.root,
                    key: SpriteKey::new(LEGACY_HUD_FLAG_SPR_HASH, 0),
                    dst: flag_rect,
                    src: None,
                    stretch: false,
                    tint: [255, 255, 255, 255],
                    scissor: flag_clip,
                }));
                part.stats.quads += 1;
            }
        }
        let name_rect = screen
            .tree
            .find(&format!("Name{slot}"))
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute)
            .unwrap_or_else(|| {
                RectI::new(root_abs.x + 28, root_abs.y + 9 + (idx as i32) * 32, 100, 12)
            });
        let name_clip = name_rect.intersect(&panel_clip);
        if !name_clip.is_empty() {
            let color = if member.online {
                [240, 244, 250]
            } else {
                [165, 178, 192]
            };
            push_text(
                part,
                screen.root,
                Arc::from(member.name.as_str()),
                color,
                name_rect,
                name_clip,
            );
        }

        let (slot_x, slot_y) = (role_rect.x, role_rect.y);
        let blood_rect = RectI::new(slot_x + 27, slot_y + 19, 58, 5);
        push_solid_rect(part, screen.root, blood_rect, [24, 12, 12, 255], panel_clip);
        let blood_w = team_vital_fill_width(member.blood_step, 58) as i32;
        if blood_w > 0 {
            let blood_fill_tint = if member.online {
                [220, 44, 44, 255]
            } else {
                [96, 96, 96, 255]
            };
            push_solid_rect(
                part,
                screen.root,
                RectI::new(slot_x + 27, slot_y + 19, blood_w, 5),
                blood_fill_tint,
                panel_clip,
            );
        }

        let mana_rect = RectI::new(slot_x + 27, slot_y + 25, 58, 2);
        push_solid_rect(part, screen.root, mana_rect, [12, 16, 28, 255], panel_clip);
        let mana_w = team_vital_fill_width(member.mana_step, 58) as i32;
        if mana_w > 0 {
            push_solid_rect(
                part,
                screen.root,
                RectI::new(slot_x + 27, slot_y + 25, mana_w, 2),
                [56, 136, 240, 255],
                panel_clip,
            );
        }

        if let Some(lv) = member.level {
            let lv_rect = RectI::new(slot_x + 16, slot_y + 18, 24, 12);
            let lv_clip = lv_rect.intersect(&panel_clip);
            if !lv_clip.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from(lv.to_string()),
                    [255, 255, 0],
                    lv_rect,
                    lv_clip,
                );
            }
        }
    }
}

fn legacy_list_rect(screen: &OpenScreen, name: &str, fallback: RectI) -> RectI {
    screen
        .tree
        .find(name)
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
        .unwrap_or(fallback)
}

fn legacy_list_rows<'a, T>(
    items: &'a [T],
    list_rect: RectI,
    panel_clip: RectI,
    row_h: i32,
    max_rows: usize,
) -> Vec<RowRect<'a, T>> {
    items
        .iter()
        .take(max_rows)
        .enumerate()
        .filter_map(|(idx, item)| {
            let rect = RectI::new(
                list_rect.x,
                list_rect.y + (idx as i32) * row_h,
                list_rect.width,
                row_h,
            );
            let scissor = rect.intersect(&list_rect).intersect(&panel_clip);
            (!scissor.is_empty()).then_some(RowRect {
                item,
                rect,
                scissor,
            })
        })
        .collect()
}

fn clamped_nearby_scroll(view: &PartyPanelView, ui: &PartyUiState) -> (usize, usize) {
    let max_nearby_scroll = view.nearby_players.len().saturating_sub(MAX_VISIBLE_NEARBY);
    let nearby_start = ui.nearby_scroll.min(max_nearby_scroll);
    (max_nearby_scroll, nearby_start)
}

fn draw_legacy_party_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &PartyPanelView,
    ui: &PartyUiState,
) {
    let member_list = legacy_list_rect(
        screen,
        "ListMember",
        RectI::new(root_rect.x + 160, root_rect.y + 58, 105, 132),
    );
    for (idx, row) in legacy_list_rows(
        &view.members,
        member_list,
        panel_clip,
        17,
        MAX_VISIBLE_MEMBERS,
    )
    .into_iter()
    .enumerate()
    {
        if ui.selected_member_dw_id == Some(row.item.dw_id) {
            append_solid_box(
                part,
                screen.root,
                row.rect,
                [60, 72, 96, 180],
                [120, 148, 190, 220],
                row.scissor,
            );
        }
        if row.item.is_leader {
            let flag_rect = RectI::new(
                member_list.x - 11,
                member_list.y + (idx as i32) * 17,
                10,
                13,
            );
            let flag_clip = flag_rect.intersect(&panel_clip);
            if !flag_clip.is_empty() {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: screen.root,
                    key: SpriteKey::new(LEGACY_MANAGE_FLAG_SPR_HASH, 0),
                    dst: flag_rect,
                    src: None,
                    stretch: false,
                    tint: [255, 255, 255, 255],
                    scissor: flag_clip,
                }));
                part.stats.quads += 1;
            }
        }
        let color = if row.item.is_leader {
            [255, 232, 140]
        } else if row.item.online {
            [240, 240, 240]
        } else {
            [160, 168, 180]
        };
        push_text(
            part,
            screen.root,
            Arc::from(row.item.name.as_str()),
            color,
            row.rect,
            row.scissor,
        );
    }

    let nearby_list = legacy_list_rect(
        screen,
        "ListNearby",
        RectI::new(root_rect.x + 23, root_rect.y + 58, 98, 222),
    );
    let (_, nearby_start) = clamped_nearby_scroll(view, ui);
    for row in legacy_list_rows(
        &view.nearby_players[nearby_start..],
        nearby_list,
        panel_clip,
        17,
        MAX_VISIBLE_NEARBY,
    ) {
        if ui.selected_nearby_dw_id == Some(row.item.dw_id) {
            append_solid_box(
                part,
                screen.root,
                row.rect,
                [60, 72, 96, 180],
                [120, 148, 190, 220],
                row.scissor,
            );
        }
        push_text(
            part,
            screen.root,
            Arc::from(row.item.name.as_str()),
            [240, 240, 240],
            row.rect,
            row.scissor,
        );
    }

    if ui.help_open {
        let (help_rect, help_clip) = clipped_rect(root_rect, panel_clip, 18, 60, 248, 92);
        if !help_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                help_rect,
                [22, 28, 42, 242],
                [180, 156, 72, 255],
                help_clip,
            );
            for (idx, line) in [
                "Party Help (P):",
                "- Select nearby -> Apply / Invite",
                "- ScrollUp/Down scrolls nearby",
                "- TeamHUD: Click=Whisper, Ctrl=Target",
            ]
            .into_iter()
            .enumerate()
            {
                let (lr, lc) = clipped_rect(
                    help_rect,
                    help_clip,
                    8,
                    8 + (idx as i32) * 18,
                    help_rect.width - 16,
                    16,
                );
                if !lc.is_empty() {
                    push_text(part, screen.root, Arc::from(line), [236, 240, 248], lr, lc);
                }
            }
        }
    }

    if let Some(prompt) = legacy_active_prompt(root_rect, panel_clip, view) {
        draw_prompt_controls(part, screen.root, &prompt);
    }

    if let Some(notice) = view.last_notice.as_ref() {
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, 370, 261, 15);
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
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, 43, 261, 14);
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
        let (_, nearby_start) = clamped_nearby_scroll(view, ui);
        for row in list_row_rects(
            &view.nearby_players[nearby_start..],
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
        draw_prompt_controls(part, screen.root, &prompt);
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

fn legacy_widget_hits(screen: &OpenScreen, panel_clip: RectI, name: &str, cursor: PointI) -> bool {
    panel_clip.contains(cursor) && crate::host::trade::widget_hit(screen, name, cursor)
}

fn handle_legacy_party_click(
    screen: &OpenScreen,
    panel_clip: RectI,
    view: &PartyPanelView,
    cursor: PointI,
    ui: &mut PartyUiState,
) -> Option<PartyClickOutcome> {
    let root_rect = screen.tree.widget(screen.root)?.absolute;
    let member_list = legacy_list_rect(
        screen,
        "ListMember",
        RectI::new(root_rect.x + 160, root_rect.y + 58, 105, 132),
    );
    if let Some(row) = legacy_list_rows(
        &view.members,
        member_list,
        panel_clip,
        17,
        MAX_VISIBLE_MEMBERS,
    )
    .into_iter()
    .find(|row| row.scissor.contains(cursor))
    {
        ui.selected_member_dw_id = Some(row.item.dw_id);
        ui.status_banner = None;
        return Some(PartyClickOutcome::Consumed);
    }

    let nearby_list = legacy_list_rect(
        screen,
        "ListNearby",
        RectI::new(root_rect.x + 23, root_rect.y + 58, 98, 222),
    );
    let (max_nearby_scroll, nearby_start) = clamped_nearby_scroll(view, ui);
    if let Some(row) = legacy_list_rows(
        &view.nearby_players[nearby_start..],
        nearby_list,
        panel_clip,
        17,
        MAX_VISIBLE_NEARBY,
    )
    .into_iter()
    .find(|row| row.scissor.contains(cursor))
    {
        ui.selected_nearby_dw_id = Some(row.item.dw_id);
        ui.status_banner = None;
        return Some(PartyClickOutcome::Consumed);
    }

    if legacy_widget_hits(screen, panel_clip, "ScrollUp", cursor) {
        ui.nearby_scroll = nearby_start.saturating_sub(1);
        return Some(PartyClickOutcome::Consumed);
    }
    if legacy_widget_hits(screen, panel_clip, "ScrollDown", cursor) {
        ui.nearby_scroll = nearby_start.saturating_add(1).min(max_nearby_scroll);
        return Some(PartyClickOutcome::Consumed);
    }
    if legacy_widget_hits(screen, panel_clip, "ScrollNearby_Btn", cursor) {
        if let Some(btn_rect) = screen
            .tree
            .find("ScrollNearby_Btn")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute)
        {
            if cursor.y <= btn_rect.center().y {
                ui.nearby_scroll = nearby_start.saturating_sub(1);
            } else {
                ui.nearby_scroll = nearby_start.saturating_add(1).min(max_nearby_scroll);
            }
        }
        return Some(PartyClickOutcome::Consumed);
    }
    if legacy_widget_hits(screen, panel_clip, "BtnHelp", cursor) {
        ui.help_open = !ui.help_open;
        return Some(PartyClickOutcome::Consumed);
    }

    if let Some(prompt) = legacy_active_prompt(root_rect, panel_clip, view) {
        if let Some(outcome) = match_prompt_click(&prompt, cursor) {
            return Some(outcome);
        }
    }

    if legacy_widget_hits(screen, panel_clip, "BtnBuildTeam", cursor) {
        return Some(PartyClickOutcome::Action(PartyActionRequest::CreateTeam));
    }
    if legacy_widget_hits(screen, panel_clip, "BtnApplyJoin", cursor) {
        return Some(match resolved_nearby_dw_id(view, ui) {
            Some(leader_dw_id) => {
                PartyClickOutcome::Action(PartyActionRequest::ApplyJoin { leader_dw_id })
            }
            None => {
                ui.status_banner = Some("Select a nearby player first".to_owned());
                PartyClickOutcome::Consumed
            }
        });
    }
    if legacy_widget_hits(screen, panel_clip, "BtnInvite", cursor) {
        return Some(match resolved_nearby_dw_id(view, ui) {
            Some(target_dw_id) => {
                PartyClickOutcome::Action(PartyActionRequest::InvitePlayer { target_dw_id })
            }
            None => {
                ui.status_banner = Some("Select a nearby player first".to_owned());
                PartyClickOutcome::Consumed
            }
        });
    }
    if legacy_widget_hits(screen, panel_clip, "BtnKick", cursor) {
        return Some(match resolved_member_dw_id(view, ui) {
            Some(member_dw_id) => {
                PartyClickOutcome::Action(PartyActionRequest::KickMember { member_dw_id })
            }
            None => {
                ui.status_banner = Some("Select a party member first".to_owned());
                PartyClickOutcome::Consumed
            }
        });
    }
    if legacy_widget_hits(screen, panel_clip, "BtnAppoint", cursor) {
        return Some(match resolved_member_dw_id(view, ui) {
            Some(member_dw_id) => {
                PartyClickOutcome::Action(PartyActionRequest::TransferLeader { member_dw_id })
            }
            None => {
                ui.status_banner = Some("Select a party member first".to_owned());
                PartyClickOutcome::Consumed
            }
        });
    }
    if legacy_widget_hits(screen, panel_clip, "BtnDismiss", cursor) {
        return Some(PartyClickOutcome::Action(PartyActionRequest::DismissTeam));
    }
    if legacy_widget_hits(screen, panel_clip, "BtnLeave", cursor) {
        return Some(PartyClickOutcome::Action(PartyActionRequest::LeaveTeam));
    }
    if legacy_widget_hits(screen, panel_clip, "BtnRejectBuildTeam", cursor) {
        return Some(PartyClickOutcome::Action(
            PartyActionRequest::SetRejectInvite {
                reject: !view.reject_invites,
            },
        ));
    }
    for (name, mode) in [
        ("BtnGoodsIndividual", 0u8),
        ("BtnGoodsLeader", 1u8),
        ("BtnGoodsInOrder", 2u8),
        ("BtnGoodsShare", 3u8),
    ] {
        if legacy_widget_hits(screen, panel_clip, name, cursor) {
            return Some(PartyClickOutcome::Action(PartyActionRequest::SetLootMode {
                mode,
            }));
        }
    }
    None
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
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): hook into host.rs scroll dispatch.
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

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;

    #[test]
    fn team_vital_fill_width_matches_legacy_paint_bar_math() {
        assert_eq!(team_vital_fill_width(0, 58), 0);
        assert_eq!(team_vital_fill_width(5, 58), 19);
        assert_eq!(team_vital_fill_width(10, 58), 38);
        assert_eq!(team_vital_fill_width(15, 58), 58);
        assert_eq!(team_vital_fill_width(99, 58), 58);
    }

    #[test]
    fn party_hud_menu_opens_draws_and_dispatches_leader_actions() {
        let hud_doc = prepare_legacy_party_hud_layout(&parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=5\nTop=36\nWidth=126\nHeight=228\n[imgRole1]\n._WndType=WndImage\n._Parent=Main\nLeft=0\nTop=6\nWidth=97\nHeight=26\n",
            LEGACY_PARTY_HUD_HASH,
        ));
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![hud_doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open_full(LEGACY_PARTY_HUD_HASH, false, false));

        let member = PartyMemberView {
            slot: 1,
            dw_id: 2002,
            name: "MateTwo".to_owned(),
            is_leader: false,
            online: true,
            camp: 1,
            attr: 0,
            route: 3,
            blood_step: 10,
            mana_step: 8,
            level: Some(60),
            map_id: 100,
            pos_x: 10,
            pos_y: 20,
        };
        let view = PartyPanelView {
            role: PartyRoleState::Leader,
            leader_id: 1001,
            loot_mode: 0,
            members: vec![member.clone()],
            nearby_players: Vec::new(),
            pending_invites: Vec::new(),
            pending_applies: Vec::new(),
            reject_invites: false,
            team_flag_0x40: false,
            last_notice: None,
        };
        let mut ui = PartyUiState::default();
        assert_eq!(
            handle_party_hud_menu_click(
                &shell,
                &view,
                &view.members,
                Some(1001),
                PointI::new(20, 50),
                &mut ui,
            ),
            Some(PartyHudMenuAction::Opened)
        );
        assert_eq!(ui.hud_menu_member_dw_id, Some(2002));

        let mut list = DrawList::default();
        draw_party_hud_menu_overlay(&shell, &mut list, (800, 600), &view, &ui);
        let kick_cmd = list
            .texts()
            .find(|t| t.text.as_ref() == "Kick")
            .expect("Leader menu must show Kick");
        assert_eq!(
            handle_party_hud_menu_click(
                &shell,
                &view,
                &view.members,
                Some(1001),
                kick_cmd.rect.center(),
                &mut ui,
            ),
            Some(PartyHudMenuAction::KickMember(2002))
        );
        assert_eq!(ui.hud_menu_member_dw_id, None);
    }

    #[test]
    fn legacy_party_scroll_buttons_and_btn_help_update_state() {
        let party_doc = prepare_legacy_party_layout(&parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=1\nTop=55\nWidth=285\nHeight=386\n\
[ListNearby]\n._WndType=WndText\n._Parent=Main\nLeft=23\nTop=58\nWidth=98\nHeight=222\n\
[ScrollUp]\n._WndType=WndButton\n._Parent=Main\nLeft=125\nTop=58\nWidth=16\nHeight=16\n\
[ScrollDown]\n._WndType=WndButton\n._Parent=Main\nLeft=125\nTop=264\nWidth=16\nHeight=16\n\
[ScrollNearby_Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=125\nTop=80\nWidth=16\nHeight=40\n\
[BtnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=250\nTop=8\nWidth=20\nHeight=20\n",
            LEGACY_PARTY_PANEL_HASH,
        ));
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![party_doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_PARTY_PANEL_HASH));
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
        {
            bind_legacy_party_widgets(screen, |_| true);
        }

        let nearby_players = (0..12)
            .map(|i| jx2_social::NearbyPlayerView {
                dw_id: 500 + i,
                name: format!("Nearby{i:02}"),
            })
            .collect();
        let view = PartyPanelView {
            role: PartyRoleState::Closed,
            nearby_players,
            ..Default::default()
        };
        let mut ui = PartyUiState::default();

        // ScrollDown increments nearby_scroll and scrolls ListNearby window.
        assert_eq!(
            handle_party_click(&shell, &view, PointI::new(134, 327), &mut ui),
            Some(PartyClickOutcome::Consumed)
        );
        assert_eq!(ui.nearby_scroll, 1);

        // ScrollUp decrements nearby_scroll back to 0.
        assert_eq!(
            handle_party_click(&shell, &view, PointI::new(134, 121), &mut ui),
            Some(PartyClickOutcome::Consumed)
        );
        assert_eq!(ui.nearby_scroll, 0);

        // Clicking lower half of ScrollNearby_Btn advances scroll.
        assert_eq!(
            handle_party_click(&shell, &view, PointI::new(134, 165), &mut ui),
            Some(PartyClickOutcome::Consumed)
        );
        assert_eq!(ui.nearby_scroll, 1);

        // BtnHelp toggles help_open.
        assert_eq!(
            handle_party_click(&shell, &view, PointI::new(261, 73), &mut ui),
            Some(PartyClickOutcome::Consumed)
        );
        assert!(ui.help_open);

        // Clamped ScrollUp when ui.nearby_scroll > max_nearby_scroll steps down from max_nearby_scroll.
        ui.nearby_scroll = 99;
        assert_eq!(
            handle_party_click(&shell, &view, PointI::new(134, 121), &mut ui),
            Some(PartyClickOutcome::Consumed)
        );
        assert_eq!(
            ui.nearby_scroll,
            view.nearby_players
                .len()
                .saturating_sub(MAX_VISIBLE_NEARBY)
                .saturating_sub(1)
        );
    }

    #[test]
    fn synthetic_party_nearby_scroll_clamps_draw_and_click_selection() {
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![party_panel_layout()]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(PARTY_PANEL_HASH));
        let nearby_players = (0..10)
            .map(|i| jx2_social::NearbyPlayerView {
                dw_id: 700 + i,
                name: format!("SynNearby{i:02}"),
            })
            .collect();
        let view = PartyPanelView {
            role: PartyRoleState::Closed,
            nearby_players,
            ..Default::default()
        };
        let mut ui = PartyUiState {
            nearby_scroll: 99,
            ..Default::default()
        };
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == PARTY_PANEL_HASH)
            .unwrap();
        let mut list = DrawList::default();
        draw_party_overlay(screen, &mut list, (800, 600), &view, &ui);
        let expected_first = &view.nearby_players[10 - MAX_VISIBLE_NEARBY];
        let first_row = list
            .texts()
            .find(|t| t.text.as_ref() == expected_first.name)
            .expect("clamped nearby scroll must render shifted first visible row");
        assert_eq!(
            handle_party_click(&shell, &view, first_row.rect.center(), &mut ui),
            Some(PartyClickOutcome::Consumed)
        );
        assert_eq!(ui.selected_nearby_dw_id, Some(expected_first.dw_id));
    }
}
