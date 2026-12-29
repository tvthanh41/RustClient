use std::sync::Arc;

use jx2_social::{PartyActionRequest, PartyPanelView};
use jx2_ui::render::append_solid_box;
use jx2_ui::{DrawItem, DrawList, OpenScreen, PointI, RectI, SpriteKey, UiQuad};

use super::super::ui_helpers::{clipped_rect, push_text};
use super::layout::{
    clamped_nearby_scroll, draw_prompt_controls, match_prompt_click, prompt_kind_and_label,
    resolved_member_dw_id, resolved_nearby_dw_id,
};
use super::{
    ActivePrompt, PartyClickOutcome, PartyUiState, PromptKind, RowRect, MAX_VISIBLE_MEMBERS,
    MAX_VISIBLE_NEARBY,
};

const LEGACY_MANAGE_FLAG_SPR_HASH: u32 = 0xd7c4_6126;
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

pub(super) fn legacy_active_prompt(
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

pub(super) fn draw_legacy_party_overlay(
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

fn legacy_widget_hits(screen: &OpenScreen, panel_clip: RectI, name: &str, cursor: PointI) -> bool {
    panel_clip.contains(cursor) && super::super::ui_helpers::widget_hit(screen, name, cursor)
}

pub(super) fn handle_legacy_party_click(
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
