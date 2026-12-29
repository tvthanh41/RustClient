use std::sync::Arc;

use jx2_social::{PartyActionRequest, PartyPanelView, PartyRoleState};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, WidgetFlags,
    WidgetId, WndClass,
};

use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};

use super::super::ui_helpers;
use super::super::ui_helpers::push_text;
use super::{
    ActivePrompt, PartyClickOutcome, PartyUiState, PromptKind, LEGACY_PARTY_HUD_HASH,
    LEGACY_PARTY_PANEL_HASH, MAX_VISIBLE_NEARBY, PARTY_PANEL_HASH, SCRIPT_PARTY_CLOSE,
};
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
            super::super::ui_helpers::ensure_button_idle_frame(screen, btn);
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
    ui_helpers::set_widget_visible(screen, "BtnBuildTeam", show_build);
    ui_helpers::set_widget_visible(screen, "BtnApplyJoin", show_apply);
    ui_helpers::set_widget_visible(screen, "BtnInvite", show_invite);
    ui_helpers::set_widget_visible(screen, "BtnKick", show_kick);
    ui_helpers::set_widget_visible(screen, "BtnAppoint", show_appoint);
    ui_helpers::set_widget_visible(screen, "BtnDismiss", show_dismiss);
    ui_helpers::set_widget_visible(screen, "BtnLeave", show_leave);

    if let Some(id) = screen.tree.find("BtnRejectBuildTeam") {
        screen.set_button_checked(id, view.reject_invites);
    }
    super::super::ui_helpers::set_widget_enabled(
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
        super::super::ui_helpers::set_widget_enabled(screen, name, is_leader);
        if let Some(id) = screen.tree.find(name) {
            screen.set_button_checked(id, view.loot_mode == mode);
        }
    }
}

pub(super) fn resolved_member_dw_id(view: &PartyPanelView, ui: &PartyUiState) -> Option<u32> {
    ui.selected_member_dw_id
        .filter(|id| view.members.iter().any(|m| m.dw_id == *id))
}

pub(super) fn resolved_nearby_dw_id(view: &PartyPanelView, ui: &PartyUiState) -> Option<u32> {
    ui.selected_nearby_dw_id
        .filter(|id| view.nearby_players.iter().any(|p| p.dw_id == *id))
}

pub(super) fn prompt_kind_and_label(view: &PartyPanelView) -> Option<(PromptKind, String)> {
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

pub(super) fn draw_prompt_controls(part: &mut DrawList, widget: WidgetId, prompt: &ActivePrompt) {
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

pub(super) fn match_prompt_click(
    prompt: &ActivePrompt,
    cursor: PointI,
) -> Option<PartyClickOutcome> {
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

pub(super) fn clamped_nearby_scroll(view: &PartyPanelView, ui: &PartyUiState) -> (usize, usize) {
    let max_nearby_scroll = view.nearby_players.len().saturating_sub(MAX_VISIBLE_NEARBY);
    let nearby_start = ui.nearby_scroll.min(max_nearby_scroll);
    (max_nearby_scroll, nearby_start)
}
