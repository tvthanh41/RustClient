use std::sync::Arc;

use jx2_social::{
    GuildActionRequest, GuildMemberSortKey, GuildNoticeKind, GuildPanelView, GuildTotemView,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::{DrawList, OpenScreen, PointI, RectI};

use super::super::ui_helpers::{clipped_rect, push_text};
use super::sub_overlay::{draw_guild_sub_overlay, handle_guild_sub_overlay_click};
use super::{
    draw_button_box, draw_edit_backdrop, draw_widget_value, format_board_line, format_member_count,
    format_member_row, format_opt, is_legacy_widget_visible, legacy_guild_widget_hits,
    legacy_roster_rows, legacy_tab3_buttons, push_button, read_trimmed_edit, GuildButtonTarget,
    GuildClickOutcome, GuildMainTab, GuildSubOverlay, GuildUiState, COMPACT_ROW_HEIGHT,
    LEGACY_GUILD_KICK_INPUT, LEGACY_GUILD_NOTICE_INPUT, LEGACY_GUILD_RULE_INPUT,
    MAX_EVENT_TAB_ROWS, OFFLINE_COLOR, ONLINE_COLOR, ROW_HEIGHT,
};
fn insert_legacy_edit_backdrop(
    part: &mut DrawList,
    screen: &OpenScreen,
    name: &str,
    fallback_y: i32,
    root_rect: RectI,
    panel_clip: RectI,
) {
    let mut bg = DrawList::default();
    draw_edit_backdrop(&mut bg, screen, name, fallback_y, root_rect, panel_clip);
    if bg.items.is_empty() {
        return;
    }
    let edit_id = screen.tree.find(name);
    let insert_at = edit_id
        .and_then(|id| part.items.iter().position(|item| item.widget() == id))
        .unwrap_or(part.items.len());
    let added_quads = bg.stats.quads;
    part.items.splice(insert_at..insert_at, bg.items);
    part.stats.quads += added_quads;
}

pub(super) fn draw_legacy_guild_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    totem_view: &GuildTotemView,
    ui: &GuildUiState,
) {
    draw_legacy_edit_backdrops(screen, part, root_rect, panel_clip, view, ui);

    let last_notice = match view {
        GuildPanelView::NotInGuild { last_notice } => {
            draw_legacy_not_in_guild(screen, part, root_rect, panel_clip, ui);
            last_notice.as_ref()
        }
        GuildPanelView::MemberSummary {
            tong_name,
            tong_name_id,
            online_member_count,
            population,
            members,
            last_notice,
            ..
        } => {
            let (name_rect, name_clip) = clipped_rect(root_rect, panel_clip, 180, 8, 240, 18);
            if !name_clip.is_empty() {
                let text = format!("{tong_name} (ID: 0x{tong_name_id:08x})");
                push_text(
                    part,
                    screen.root,
                    Arc::from(text.as_str()),
                    [255, 224, 140],
                    name_rect,
                    name_clip,
                );
            }
            let member_count =
                format_member_count(*online_member_count, *population, members.is_empty());
            match ui.active_tab {
                GuildMainTab::Overview => draw_legacy_overview_tab(
                    screen,
                    part,
                    root_rect,
                    panel_clip,
                    view,
                    member_count,
                ),
                GuildMainTab::Members => draw_legacy_members_tab(
                    screen,
                    part,
                    root_rect,
                    panel_clip,
                    view,
                    member_count,
                    ui,
                ),
                GuildMainTab::Manage => {
                    draw_legacy_manage_tab(screen, part, root_rect, panel_clip, view);
                }
                GuildMainTab::Events => {
                    draw_legacy_events_tab(
                        screen, part, root_rect, panel_clip, view, totem_view, ui,
                    );
                }
            }
            last_notice.as_ref()
        }
    };

    if let Some(notice) = last_notice {
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 340, 35, 210, 18);
        if !scissor.is_empty() {
            let color = match notice.kind {
                GuildNoticeKind::Error => [255, 140, 120],
                GuildNoticeKind::Ack => [160, 236, 176],
                GuildNoticeKind::MembershipCleared => [255, 224, 128],
            };
            push_text(
                part,
                screen.root,
                Arc::from(notice.text.as_str()),
                color,
                rect,
                scissor,
            );
        }
    }
    if let Some(banner) = ui.status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, 430, 576, 18);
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
    draw_guild_sub_overlay(screen, part, root_rect, panel_clip, ui);
}

fn draw_legacy_edit_backdrops(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    ui: &GuildUiState,
) {
    if matches!(view, GuildPanelView::MemberSummary { .. }) {
        match ui.active_tab {
            GuildMainTab::Overview => {
                insert_legacy_edit_backdrop(
                    part,
                    screen,
                    LEGACY_GUILD_KICK_INPUT,
                    284,
                    root_rect,
                    panel_clip,
                );
                insert_legacy_edit_backdrop(
                    part,
                    screen,
                    LEGACY_GUILD_NOTICE_INPUT,
                    327,
                    root_rect,
                    panel_clip,
                );
            }
            GuildMainTab::Manage => {
                insert_legacy_edit_backdrop(
                    part,
                    screen,
                    LEGACY_GUILD_RULE_INPUT,
                    301,
                    root_rect,
                    panel_clip,
                );
            }
            GuildMainTab::Members | GuildMainTab::Events => {}
        }
    }
}

fn draw_legacy_not_in_guild(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    ui: &GuildUiState,
) {
    let (rect, scissor) = clipped_rect(root_rect, panel_clip, 24, 96, 540, 20);
    if !scissor.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("Not in a guild"),
            [200, 208, 220],
            rect,
            scissor,
        );
    }
    let mut create_btns = Vec::new();
    push_button(
        &mut create_btns,
        root_rect,
        panel_clip,
        (24, 126, 96, 22),
        "Create",
        GuildButtonTarget::OpenOverlay(GuildSubOverlay::Create),
        ui.active_overlay == GuildSubOverlay::Create,
    );
    for btn in create_btns {
        draw_button_box(part, screen.root, &btn);
    }
}

fn draw_legacy_overview_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    member_count: String,
) {
    let GuildPanelView::MemberSummary {
        tong_title,
        tong_figure,
        tong_flag,
        level,
        population,
        rank,
        cash,
        personal_liveness,
        rule_text,
        notice_text,
        recent_events,
        ..
    } = view
    else {
        return;
    };
    let summary = format!(
                    "Title: {tong_title} | Fig: {tong_figure} Flag: {tong_flag} | Lv: {} Pop: {} Rank: {} Cash: {} | Liveness: {}",
                    format_opt(*level),
                    format_opt(*population),
                    format_opt(*rank),
                    format_opt(*cash),
                    format_opt(*personal_liveness),
                );
    let (rect, scissor) = clipped_rect(root_rect, panel_clip, 16, 88, 550, 18);
    if !scissor.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from(summary.as_str()),
            [220, 232, 240],
            rect,
            scissor,
        );
    }
    for (y, line) in [
        (108, format_board_line("Rule", rule_text)),
        (126, format_board_line("Notice", notice_text)),
    ] {
        let (board_rect, board_clip) = clipped_rect(root_rect, panel_clip, 16, y, 550, ROW_HEIGHT);
        if !board_clip.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(line.as_str()),
                [236, 228, 196],
                board_rect,
                board_clip,
            );
        }
    }
    let skip = recent_events.len().saturating_sub(5);
    for (idx, ev) in recent_events.iter().skip(skip).enumerate() {
        let (ev_rect, ev_clip) = clipped_rect(
            root_rect,
            panel_clip,
            16,
            146 + (idx as i32) * ROW_HEIGHT,
            550,
            ROW_HEIGHT,
        );
        if !ev_clip.is_empty() {
            let line = format!("[{}] {}", ev.timestamp_or_id, ev.message);
            push_text(
                part,
                screen.root,
                Arc::from(line.as_str()),
                [228, 234, 242],
                ev_rect,
                ev_clip,
            );
        }
    }
    if let Some(kick_rect) = screen
        .tree
        .find(LEGACY_GUILD_KICK_INPUT)
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
    {
        let lbl_rect = RectI::new(kick_rect.x - 42, kick_rect.y + 1, 38, 16);
        let lbl_clip = lbl_rect.intersect(&panel_clip);
        if !lbl_clip.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from("Kick:"),
                [200, 208, 220],
                lbl_rect,
                lbl_clip,
            );
        }
    }
    draw_widget_value(
        part,
        screen,
        panel_clip,
        "Tab0/TxtTongMemberCount",
        &member_count,
    );
}

fn draw_legacy_members_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    member_count: String,
    ui: &GuildUiState,
) {
    let GuildPanelView::MemberSummary {
        level,
        cash,
        personal_liveness,
        members,
        ..
    } = view
    else {
        return;
    };
    let (list_rect, rows) = legacy_roster_rows(screen, root_rect, panel_clip, members, ui);
    if rows.is_empty() {
        let empty_rect = RectI::new(
            list_rect.x + 6,
            list_rect.y + 4,
            (list_rect.width - 12).max(1),
            ROW_HEIGHT,
        );
        let empty_clip = empty_rect.intersect(&list_rect).intersect(&panel_clip);
        if !empty_clip.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from("No guild members loaded"),
                [170, 180, 196],
                empty_rect,
                empty_clip,
            );
        }
    } else {
        for (rect, scissor, member) in rows {
            let color = if member.online {
                ONLINE_COLOR
            } else {
                OFFLINE_COLOR
            };
            let line = format_member_row(&member);
            push_text(
                part,
                screen.root,
                Arc::from(line.as_str()),
                color,
                rect,
                scissor,
            );
        }
    }
    for (name, val) in [
        ("Tab1/txtTongLevel", format_opt(*level)),
        ("Tab1/txtTongCash", format!("Cash: {}", format_opt(*cash))),
        (
            "Tab1/txtLiveness",
            format!("Liveness: {}", format_opt(*personal_liveness)),
        ),
        ("Tab1/TxtTongMemberCount", member_count),
    ] {
        draw_widget_value(part, screen, panel_clip, name, &val);
    }
}

fn draw_legacy_manage_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
) {
    let GuildPanelView::MemberSummary { rule_text, .. } = view else {
        return;
    };
    let rule_line = format_board_line("Rule", rule_text);
    let (rect, scissor) = clipped_rect(root_rect, panel_clip, 16, 88, 550, 18);
    if !scissor.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from(rule_line.as_str()),
            [236, 228, 196],
            rect,
            scissor,
        );
    }
}

fn draw_legacy_events_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    totem_view: &GuildTotemView,
    ui: &GuildUiState,
) {
    let GuildPanelView::MemberSummary { recent_events, .. } = view else {
        return;
    };
    for btn in legacy_tab3_buttons(root_rect, panel_clip, true) {
        draw_button_box(part, screen.root, &btn);
    }
    let (box_rect, box_clip) = clipped_rect(root_rect, panel_clip, 12, 86, 560, 286);
    if !box_clip.is_empty() {
        append_solid_box(
            part,
            screen.root,
            box_rect,
            [16, 20, 28, 220],
            [90, 102, 124, 255],
            box_clip,
        );
    }
    if recent_events.is_empty() {
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 18, 92, 548, ROW_HEIGHT);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from("No recent guild events"),
                [170, 180, 196],
                rect,
                scissor,
            );
        }
    } else {
        let max_scroll = recent_events.len().saturating_sub(MAX_EVENT_TAB_ROWS);
        let start = ui.event_scroll.min(max_scroll);
        for (idx, ev) in recent_events
            .iter()
            .skip(start)
            .take(MAX_EVENT_TAB_ROWS)
            .enumerate()
        {
            let (ev_rect, ev_clip) = clipped_rect(
                root_rect,
                panel_clip,
                18,
                90 + (idx as i32) * COMPACT_ROW_HEIGHT,
                548,
                COMPACT_ROW_HEIGHT,
            );
            if !ev_clip.is_empty() {
                let line = format!("[{}] {}", ev.timestamp_or_id, ev.message);
                push_text(
                    part,
                    screen.root,
                    Arc::from(line.as_str()),
                    [228, 234, 242],
                    ev_rect,
                    ev_clip,
                );
            }
        }
    }
    draw_totem_tab_values(screen, part, panel_clip, totem_view);
}
fn draw_totem_tab_values(
    screen: &OpenScreen,
    part: &mut DrawList,
    panel_clip: RectI,
    totem_view: &GuildTotemView,
) {
    let active = totem_view
        .totem_id
        .and_then(|id| totem_view.catalog.iter().find(|e| e.id == id));
    draw_widget_value(
        part,
        screen,
        panel_clip,
        "Tab3/txtTotemType",
        active.map(|e| e.name.as_str()).unwrap_or("-"),
    );
    draw_widget_value(
        part,
        screen,
        panel_clip,
        "Tab3/txtTotemLevel",
        &format_opt(totem_view.totem_param),
    );
    draw_widget_value(
        part,
        screen,
        panel_clip,
        "Tab3/txtShopLevel",
        &format_opt(active.map(|e| e.shop_level)),
    );
    draw_widget_value(
        part,
        screen,
        panel_clip,
        "Tab3/txtTongCashCostPerWeek",
        &format_opt(active.map(|e| e.cash_cost_per_week)),
    );
    for idx in 0..5 {
        let val = totem_view
            .totem_materials
            .map(|m| m[idx].to_string())
            .unwrap_or_else(|| "-".to_owned());
        draw_widget_value(
            part,
            screen,
            panel_clip,
            &format!("Tab3/txtTotemMaterial_{idx}"),
            &val,
        );
    }
}

pub(super) fn handle_legacy_guild_click(
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    cursor: PointI,
    ui: &mut GuildUiState,
) -> Option<GuildClickOutcome> {
    if let Some(outcome) = handle_guild_sub_overlay_click(screen, root_rect, panel_clip, cursor, ui)
    {
        return Some(outcome);
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab1/BtnRefresh", cursor, true) {
        let req = match view {
            GuildPanelView::MemberSummary { .. } => GuildActionRequest::QueryRosterAllRanks,
            GuildPanelView::NotInGuild { .. } => GuildActionRequest::RefreshBaseInfo,
        };
        return Some(GuildClickOutcome::Action(req));
    }
    if matches!(view, GuildPanelView::NotInGuild { .. }) {
        let mut create_btns = Vec::new();
        push_button(
            &mut create_btns,
            root_rect,
            panel_clip,
            (24, 126, 96, 22),
            "Create",
            GuildButtonTarget::OpenOverlay(GuildSubOverlay::Create),
            false,
        );
        if create_btns.into_iter().any(|b| b.scissor.contains(cursor)) {
            ui.active_overlay = GuildSubOverlay::Create;
            ui.status_banner = None;
            return Some(GuildClickOutcome::Consumed);
        }
    }
    let GuildPanelView::MemberSummary {
        members,
        recent_events,
        ..
    } = view
    else {
        return None;
    };

    if ui.active_tab == GuildMainTab::Members {
        if legacy_guild_widget_hits(screen, panel_clip, "Tab1/BtnOnLine", cursor, true) {
            ui.online_only = !ui.online_only;
            ui.roster_scroll = 0;
            return Some(GuildClickOutcome::Consumed);
        }
        for (btn_name, sort_key) in [
            ("Tab1/BtnName", GuildMemberSortKey::Name),
            ("Tab1/BtnLevel", GuildMemberSortKey::Level),
            ("Tab1/BtnTitle", GuildMemberSortKey::Title),
            ("Tab1/BtnFaction", GuildMemberSortKey::Contribution),
        ] {
            if legacy_guild_widget_hits(screen, panel_clip, btn_name, cursor, true) {
                ui.toggle_sort(sort_key);
                return Some(GuildClickOutcome::Consumed);
            }
        }
        if let Some(id) = screen.tree.find("Tab1/Filter_listFilter") {
            if is_legacy_widget_visible(screen, id) {
                if let Some(w) = screen.tree.widget(id) {
                    let header_rect = RectI::new(w.absolute.x, w.absolute.y, w.absolute.width, 20);
                    if header_rect.intersect(&panel_clip).contains(cursor) {
                        ui.toggle_sort(GuildMemberSortKey::Contribution);
                        return Some(GuildClickOutcome::Consumed);
                    }
                }
            }
        }
        let (_, rows) = legacy_roster_rows(screen, root_rect, panel_clip, members, ui);
        if let Some((_, _, member)) = rows
            .into_iter()
            .find(|(_, scissor, _)| scissor.contains(cursor))
        {
            return Some(GuildClickOutcome::WhisperMember(member.name));
        }
    }

    if ui.active_tab == GuildMainTab::Events {
        if let Some(btn) = legacy_tab3_buttons(root_rect, panel_clip, true)
            .into_iter()
            .find(|b| b.scissor.contains(cursor))
        {
            return match btn.target {
                GuildButtonTarget::RefreshEvents => Some(GuildClickOutcome::Action(
                    GuildActionRequest::QueryAllEvents,
                )),
                GuildButtonTarget::EventScrollUp => {
                    ui.event_scroll = ui.event_scroll.saturating_sub(1);
                    Some(GuildClickOutcome::Consumed)
                }
                GuildButtonTarget::EventScrollDown => {
                    let max_scroll = recent_events.len().saturating_sub(MAX_EVENT_TAB_ROWS);
                    ui.event_scroll = ui.event_scroll.saturating_add(1).min(max_scroll);
                    Some(GuildClickOutcome::Consumed)
                }
                _ => None,
            };
        }
    }

    if legacy_guild_widget_hits(screen, panel_clip, "Tab0/BtnTongKick", cursor, true) {
        return Some(GuildClickOutcome::Action(GuildActionRequest::KickMember {
            member_name: read_trimmed_edit(screen, LEGACY_GUILD_KICK_INPUT),
        }));
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab0/BtnUpdateMsg", cursor, true) {
        return Some(GuildClickOutcome::Action(GuildActionRequest::PostNotice {
            text: read_trimmed_edit(screen, LEGACY_GUILD_NOTICE_INPUT),
        }));
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab0/BtnTongExit", cursor, true) {
        return Some(GuildClickOutcome::Action(GuildActionRequest::LeaveGuild));
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab2/BtnUpdateMsg", cursor, true) {
        return Some(GuildClickOutcome::Action(GuildActionRequest::UpdateRule {
            text: read_trimmed_edit(screen, LEGACY_GUILD_RULE_INPUT),
        }));
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab0/BtnTongAgent", cursor, true) {
        ui.active_overlay = GuildSubOverlay::Appoint;
        ui.status_banner = None;
        return Some(GuildClickOutcome::Consumed);
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab0/BtnTongDemise", cursor, true) {
        ui.active_overlay = GuildSubOverlay::Demise;
        ui.status_banner = None;
        return Some(GuildClickOutcome::Consumed);
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab0/BtnTongMemberRemove", cursor, true) {
        ui.status_banner = Some("Dismiss guild is disabled on server (0x11 NO-OP)".to_owned());
        return Some(GuildClickOutcome::Consumed);
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab1/BtnTongTitle", cursor, true) {
        ui.active_overlay = GuildSubOverlay::Title;
        ui.status_banner = None;
        return Some(GuildClickOutcome::Consumed);
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab1/BtnOperation", cursor, true) {
        ui.active_overlay = GuildSubOverlay::Operation;
        ui.status_banner = None;
        return Some(GuildClickOutcome::Consumed);
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab2/BtnUpdateLimit", cursor, true) {
        ui.active_overlay = GuildSubOverlay::Permissions;
        ui.status_banner = None;
        return Some(GuildClickOutcome::Consumed);
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab3/BtnChangeTotem", cursor, true) {
        return Some(GuildClickOutcome::Action(
            GuildActionRequest::TotemButtonClick { btn_id: 0 },
        ));
    }
    if legacy_guild_widget_hits(screen, panel_clip, "Tab3/BtnShop", cursor, true) {
        return Some(GuildClickOutcome::Action(
            GuildActionRequest::TotemButtonClick { btn_id: 1 },
        ));
    }
    for idx in 0..5u32 {
        let name = format!("Tab3/btnHandinMaterial_{idx}");
        if legacy_guild_widget_hits(screen, panel_clip, &name, cursor, true) {
            return Some(GuildClickOutcome::Action(
                GuildActionRequest::TotemButtonClick { btn_id: 3 + idx },
            ));
        }
    }
    None
}
