use std::sync::Arc;

use jx2_social::{
    filter_and_sort_members, GuildActionRequest, GuildMemberSortKey, GuildNoticeKind,
    GuildPanelView, GuildTotemView,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::{DawnUiShell, DrawList, OpenScreen, PointI, RectI, WidgetFlags, WidgetId};

use super::super::ui_helpers::{clipped_rect, push_text};
use super::legacy_panel::{draw_legacy_guild_overlay, handle_legacy_guild_click};
use super::sub_overlay::{draw_guild_sub_overlay, handle_guild_sub_overlay_click};
use super::{
    draw_button_box, draw_edit_backdrop, format_board_line, format_member_count, format_member_row,
    format_opt, is_guild_panel_hash, legacy_list_member_rect, push_button, read_trimmed_edit,
    synthetic_roster_rows, GuildButton, GuildButtonTarget, GuildClickOutcome, GuildMainTab,
    GuildSubOverlay, GuildUiState, BANNER_Y_OFFSET, BOARD_NOTICE_Y_OFFSET, BOARD_RULE_Y_OFFSET,
    BTN_HEIGHT, BTN_ROW1_Y_OFFSET, BTN_ROW2_Y_OFFSET, COMPACT_ROW_HEIGHT, EVENTS_HDR_Y_OFFSET,
    EVENTS_TAB_LIST_Y_OFFSET, EVENTS_TAB_TOOLBAR_Y_OFFSET, EVENTS_Y_OFFSET, EVENT_TAB_ROW_HEIGHT,
    GUILD_KICK_INPUT, GUILD_NOTICE_INPUT, GUILD_RULE_INPUT, HEADER_Y_OFFSET, IDENTITY_Y_OFFSET,
    KICK_ROW_Y_OFFSET, LEGACY_GUILD_PANEL_HASH, MAX_EVENT_TAB_ROWS, MAX_OVERVIEW_EVENTS,
    NOTICE_ROW_Y_OFFSET, NOTICE_Y_OFFSET, OFFLINE_COLOR, ONLINE_COLOR, ROSTER_HEADER_Y_OFFSET,
    ROSTER_LIST_Y_OFFSET, ROSTER_TOOLBAR_Y_OFFSET, ROSTER_VISIBLE_ROWS, ROW_BTN_WIDTH,
    ROW_BTN_X_OFFSET, ROW_HEIGHT, RULE_ROW_Y_OFFSET, TAB_BAR_HEIGHT, TAB_BAR_Y_OFFSET,
    TELEMETRY_Y_OFFSET,
};
fn guild_buttons(
    root: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    ui: &GuildUiState,
) -> Vec<GuildButton> {
    let mut buttons = Vec::new();
    for (x, w, tab, label) in [
        (12, 108, GuildMainTab::Overview, "Tổng quan"),
        (126, 108, GuildMainTab::Members, "Thành viên"),
        (240, 108, GuildMainTab::Manage, "Quản lý"),
        (354, 114, GuildMainTab::Events, "Nhật ký"),
    ] {
        push_button(
            &mut buttons,
            root,
            panel_clip,
            (x, TAB_BAR_Y_OFFSET, w, TAB_BAR_HEIGHT),
            label,
            GuildButtonTarget::SelectTab(tab),
            ui.active_tab == tab,
        );
    }

    let in_guild = matches!(view, GuildPanelView::MemberSummary { .. });
    match ui.active_tab {
        GuildMainTab::Overview => {
            overview_tab_buttons(root, panel_clip, in_guild, ui, &mut buttons);
        }
        GuildMainTab::Members => {
            members_tab_buttons(root, panel_clip, in_guild, ui, &mut buttons);
        }
        GuildMainTab::Manage => {
            manage_tab_buttons(root, panel_clip, in_guild, &mut buttons);
        }
        GuildMainTab::Events => {
            events_tab_buttons(root, panel_clip, in_guild, &mut buttons);
        }
    }
    buttons
}

fn overview_tab_buttons(
    root: RectI,
    panel_clip: RectI,
    in_guild: bool,
    ui: &GuildUiState,
    buttons: &mut Vec<GuildButton>,
) {
    push_button(
        buttons,
        root,
        panel_clip,
        (378, HEADER_Y_OFFSET, 90, 20),
        "Refresh",
        GuildButtonTarget::RefreshBase,
        false,
    );
    if !in_guild {
        push_button(
            buttons,
            root,
            panel_clip,
            (198, BTN_ROW1_Y_OFFSET, 86, BTN_HEIGHT),
            "Create",
            GuildButtonTarget::OpenOverlay(GuildSubOverlay::Create),
            ui.active_overlay == GuildSubOverlay::Create,
        );
    } else {
        push_button(
            buttons,
            root,
            panel_clip,
            (
                ROW_BTN_X_OFFSET,
                KICK_ROW_Y_OFFSET,
                ROW_BTN_WIDTH,
                BTN_HEIGHT,
            ),
            "Kick",
            GuildButtonTarget::Kick,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (
                ROW_BTN_X_OFFSET,
                RULE_ROW_Y_OFFSET,
                ROW_BTN_WIDTH,
                BTN_HEIGHT,
            ),
            "Update Rule",
            GuildButtonTarget::UpdateRule,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (
                ROW_BTN_X_OFFSET,
                NOTICE_ROW_Y_OFFSET,
                ROW_BTN_WIDTH,
                BTN_HEIGHT,
            ),
            "Post Notice",
            GuildButtonTarget::PostNotice,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (12, BTN_ROW1_Y_OFFSET, 88, BTN_HEIGHT),
            "Leave",
            GuildButtonTarget::Leave,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (106, BTN_ROW1_Y_OFFSET, 86, BTN_HEIGHT),
            "Dismiss",
            GuildButtonTarget::DismissNonDestructive,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (198, BTN_ROW1_Y_OFFSET, 86, BTN_HEIGHT),
            "Create",
            GuildButtonTarget::OpenOverlay(GuildSubOverlay::Create),
            ui.active_overlay == GuildSubOverlay::Create,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (290, BTN_ROW1_Y_OFFSET, 86, BTN_HEIGHT),
            "Appoint",
            GuildButtonTarget::OpenOverlay(GuildSubOverlay::Appoint),
            ui.active_overlay == GuildSubOverlay::Appoint,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (382, BTN_ROW1_Y_OFFSET, 86, BTN_HEIGHT),
            "Treasury",
            GuildButtonTarget::OpenOverlay(GuildSubOverlay::Salary),
            ui.active_overlay == GuildSubOverlay::Salary,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (12, BTN_ROW2_Y_OFFSET, 118, BTN_HEIGHT),
            "Totem",
            GuildButtonTarget::OpenOverlay(GuildSubOverlay::Totem),
            ui.active_overlay == GuildSubOverlay::Totem,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (136, BTN_ROW2_Y_OFFSET, 118, BTN_HEIGHT),
            "MemberList",
            GuildButtonTarget::RefreshRoster,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (260, BTN_ROW2_Y_OFFSET, 118, BTN_HEIGHT),
            "EventHistory",
            GuildButtonTarget::RefreshEvents,
            false,
        );
    }
}

fn members_tab_buttons(
    root: RectI,
    panel_clip: RectI,
    in_guild: bool,
    ui: &GuildUiState,
    buttons: &mut Vec<GuildButton>,
) {
    push_button(
        buttons,
        root,
        panel_clip,
        (378, HEADER_Y_OFFSET, 90, 20),
        "Refresh",
        GuildButtonTarget::RefreshRoster,
        false,
    );
    if in_guild {
        push_button(
            buttons,
            root,
            panel_clip,
            (12, ROSTER_TOOLBAR_Y_OFFSET, 112, 20),
            if ui.online_only {
                "[x] Online"
            } else {
                "[ ] Online"
            },
            GuildButtonTarget::ToggleOnline,
            ui.online_only,
        );
        for (x, w, label, key) in [
            (12, 152, "Name", GuildMemberSortKey::Name),
            (168, 64, "Level", GuildMemberSortKey::Level),
            (236, 128, "Title", GuildMemberSortKey::Title),
            (368, 100, "Contribution", GuildMemberSortKey::Contribution),
        ] {
            push_button(
                buttons,
                root,
                panel_clip,
                (x, ROSTER_HEADER_Y_OFFSET, w, 20),
                label,
                GuildButtonTarget::SortBy(key),
                ui.sort_key == key,
            );
        }
    }
}

fn manage_tab_buttons(
    root: RectI,
    panel_clip: RectI,
    in_guild: bool,
    buttons: &mut Vec<GuildButton>,
) {
    push_button(
        buttons,
        root,
        panel_clip,
        (378, HEADER_Y_OFFSET, 90, 20),
        "Refresh",
        GuildButtonTarget::RefreshBase,
        false,
    );
    if in_guild {
        push_button(
            buttons,
            root,
            panel_clip,
            (
                ROW_BTN_X_OFFSET,
                KICK_ROW_Y_OFFSET,
                ROW_BTN_WIDTH,
                BTN_HEIGHT,
            ),
            "Kick",
            GuildButtonTarget::Kick,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (
                ROW_BTN_X_OFFSET,
                RULE_ROW_Y_OFFSET,
                ROW_BTN_WIDTH,
                BTN_HEIGHT,
            ),
            "Update Rule",
            GuildButtonTarget::UpdateRule,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (
                ROW_BTN_X_OFFSET,
                NOTICE_ROW_Y_OFFSET,
                ROW_BTN_WIDTH,
                BTN_HEIGHT,
            ),
            "Post Notice",
            GuildButtonTarget::PostNotice,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (12, BTN_ROW1_Y_OFFSET, 88, BTN_HEIGHT),
            "Leave",
            GuildButtonTarget::Leave,
            false,
        );
    }
}

fn events_tab_buttons(
    root: RectI,
    panel_clip: RectI,
    in_guild: bool,
    buttons: &mut Vec<GuildButton>,
) {
    if in_guild {
        push_button(
            buttons,
            root,
            panel_clip,
            (12, EVENTS_TAB_TOOLBAR_Y_OFFSET, 148, 20),
            "Làm mới nhật ký",
            GuildButtonTarget::RefreshEvents,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (364, EVENTS_TAB_TOOLBAR_Y_OFFSET, 48, 20),
            "Up",
            GuildButtonTarget::EventScrollUp,
            false,
        );
        push_button(
            buttons,
            root,
            panel_clip,
            (418, EVENTS_TAB_TOOLBAR_Y_OFFSET, 50, 20),
            "Down",
            GuildButtonTarget::EventScrollDown,
            false,
        );
    }
}

/// Draws the Guild panel backdrop, tabs, identity/telemetry fields, roster/boards/events, controls, and feedback.
pub(crate) fn draw_guild_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &GuildPanelView,
    totem_view: &GuildTotemView,
    ui: &GuildUiState,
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

    if screen.hash == LEGACY_GUILD_PANEL_HASH {
        draw_legacy_guild_overlay(
            screen,
            part,
            root.absolute,
            panel_clip,
            view,
            totem_view,
            ui,
        );
        return;
    }

    draw_synthetic_guild_background(screen, part, root.absolute, panel_clip, view, ui);

    let last_notice = match view {
        GuildPanelView::NotInGuild { last_notice } => {
            draw_synthetic_not_in_guild(screen, part, root.absolute, panel_clip);
            last_notice.as_ref()
        }
        GuildPanelView::MemberSummary {
            tong_name,
            tong_name_id,
            last_notice,
            ..
        } => {
            let (name_rect, name_clip) =
                clipped_rect(root.absolute, panel_clip, 120, HEADER_Y_OFFSET, 250, 20);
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

            match ui.active_tab {
                GuildMainTab::Overview => {
                    draw_synthetic_overview_tab(screen, part, root.absolute, panel_clip, view);
                }
                GuildMainTab::Members => {
                    draw_synthetic_members_tab(screen, part, root.absolute, panel_clip, view, ui);
                }
                GuildMainTab::Manage => {
                    draw_synthetic_manage_tab(screen, part, root.absolute, panel_clip, view);
                }
                GuildMainTab::Events => {
                    draw_synthetic_events_tab(screen, part, root.absolute, panel_clip, view, ui);
                }
            }

            last_notice.as_ref()
        }
    };

    for btn in guild_buttons(root.absolute, panel_clip, view, ui) {
        draw_button_box(part, screen.root, &btn);
    }

    if ui.active_tab != GuildMainTab::Events {
        if let Some(notice) = last_notice {
            let (rect, scissor) =
                clipped_rect(root.absolute, panel_clip, 12, NOTICE_Y_OFFSET, 456, 18);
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
    }

    if let Some(banner) = ui.status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 12, BANNER_Y_OFFSET, 456, 22);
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
    draw_guild_sub_overlay(screen, part, root.absolute, panel_clip, ui);
}

fn draw_synthetic_guild_background(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    ui: &GuildUiState,
) {
    let show_edits = matches!(view, GuildPanelView::MemberSummary { .. })
        && matches!(ui.active_tab, GuildMainTab::Overview | GuildMainTab::Manage);
    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root_rect,
        [20, 24, 34, 224],
        [120, 130, 150, 255],
        panel_clip,
    );
    if show_edits {
        for (name, y) in [
            (GUILD_KICK_INPUT, KICK_ROW_Y_OFFSET + 1),
            (GUILD_RULE_INPUT, RULE_ROW_Y_OFFSET + 1),
            (GUILD_NOTICE_INPUT, NOTICE_ROW_Y_OFFSET + 1),
        ] {
            draw_edit_backdrop(&mut bg, screen, name, y, root_rect, panel_clip);
        }
    } else {
        let edit_ids: [Option<WidgetId>; 3] = [
            screen.tree.find(GUILD_KICK_INPUT),
            screen.tree.find(GUILD_RULE_INPUT),
            screen.tree.find(GUILD_NOTICE_INPUT),
        ];
        part.items
            .retain(|item| !edit_ids.contains(&Some(item.widget())));
    }
    // DawnUiShell emits widget text and caret overlays before calling screen overlays, so prepend.
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;
}

fn draw_synthetic_not_in_guild(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
) {
    let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, 56, 456, 20);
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
}

fn draw_synthetic_overview_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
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
    let (title_rect, title_clip) = clipped_rect(
        root_rect,
        panel_clip,
        12,
        IDENTITY_Y_OFFSET,
        224,
        COMPACT_ROW_HEIGHT,
    );
    if !title_clip.is_empty() {
        let text = format!("Title: {tong_title}");
        push_text(
            part,
            screen.root,
            Arc::from(text.as_str()),
            [220, 228, 240],
            title_rect,
            title_clip,
        );
    }

    let (fig_rect, fig_clip) = clipped_rect(
        root_rect,
        panel_clip,
        244,
        IDENTITY_Y_OFFSET,
        224,
        COMPACT_ROW_HEIGHT,
    );
    if !fig_clip.is_empty() {
        let text = format!("Figure: {tong_figure}  Flag: {tong_flag}");
        push_text(
            part,
            screen.root,
            Arc::from(text.as_str()),
            [200, 220, 245],
            fig_rect,
            fig_clip,
        );
    }

    for (x, w, text) in [
        (12, 74, format!("Level: {}", format_opt(*level))),
        (88, 86, format!("Pop: {}", format_opt(*population))),
        (176, 70, format!("Rank: {}", format_opt(*rank))),
        (248, 108, format!("Cash: {}", format_opt(*cash))),
        (
            360,
            110,
            format!("Liveness: {}", format_opt(*personal_liveness)),
        ),
    ] {
        let (rect, scissor) = clipped_rect(
            root_rect,
            panel_clip,
            x,
            TELEMETRY_Y_OFFSET,
            w,
            COMPACT_ROW_HEIGHT,
        );
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(text.as_str()),
                [220, 232, 240],
                rect,
                scissor,
            );
        }
    }

    for (y, line) in [
        (BOARD_RULE_Y_OFFSET, format_board_line("Rule", rule_text)),
        (
            BOARD_NOTICE_Y_OFFSET,
            format_board_line("Notice", notice_text),
        ),
    ] {
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, y, 456, COMPACT_ROW_HEIGHT);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(line.as_str()),
                [236, 228, 196],
                rect,
                scissor,
            );
        }
    }

    let (ev_hdr_rect, ev_hdr_clip) = clipped_rect(
        root_rect,
        panel_clip,
        12,
        EVENTS_HDR_Y_OFFSET,
        456,
        COMPACT_ROW_HEIGHT,
    );
    if !ev_hdr_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("RECENT EVENTS"),
            [255, 216, 128],
            ev_hdr_rect,
            ev_hdr_clip,
        );
    }

    if recent_events.is_empty() {
        let (rect, scissor) = clipped_rect(
            root_rect,
            panel_clip,
            12,
            EVENTS_Y_OFFSET,
            456,
            COMPACT_ROW_HEIGHT,
        );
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
        let skip = recent_events.len().saturating_sub(MAX_OVERVIEW_EVENTS);
        for (row_idx, ev) in recent_events.iter().skip(skip).enumerate() {
            let (rect, scissor) = clipped_rect(
                root_rect,
                panel_clip,
                12,
                EVENTS_Y_OFFSET + (row_idx as i32) * COMPACT_ROW_HEIGHT,
                456,
                COMPACT_ROW_HEIGHT,
            );
            if !scissor.is_empty() {
                let line = format!("[{}] {}", ev.timestamp_or_id, ev.message);
                push_text(
                    part,
                    screen.root,
                    Arc::from(line.as_str()),
                    [228, 234, 242],
                    rect,
                    scissor,
                );
            }
        }
    }

    for (y, label) in [
        (KICK_ROW_Y_OFFSET, "Kick:"),
        (RULE_ROW_Y_OFFSET, "Rule:"),
        (NOTICE_ROW_Y_OFFSET, "Notice:"),
    ] {
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, y, 68, BTN_HEIGHT);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(label),
                [200, 208, 220],
                rect,
                scissor,
            );
        }
    }
}

fn draw_synthetic_members_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    ui: &GuildUiState,
) {
    let GuildPanelView::MemberSummary {
        online_member_count,
        population,
        level,
        cash,
        personal_liveness,
        members,
        ..
    } = view
    else {
        return;
    };
    let count_str = format_member_count(*online_member_count, *population, members.is_empty());
    let summary = format!(
        "Members: {count_str} | Lv:{} Cash:{} Live:{}",
        format_opt(*level),
        format_opt(*cash),
        format_opt(*personal_liveness),
    );
    let (sum_rect, sum_clip) = clipped_rect(
        root_rect,
        panel_clip,
        130,
        ROSTER_TOOLBAR_Y_OFFSET + 2,
        338,
        ROW_HEIGHT,
    );
    if !sum_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from(summary.as_str()),
            [220, 232, 240],
            sum_rect,
            sum_clip,
        );
    }
    let rows = synthetic_roster_rows(root_rect, panel_clip, members, ui);
    if rows.is_empty() {
        let (rect, scissor) = clipped_rect(
            root_rect,
            panel_clip,
            12,
            ROSTER_LIST_Y_OFFSET,
            456,
            ROW_HEIGHT,
        );
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from("No guild members loaded"),
                [170, 180, 196],
                rect,
                scissor,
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
}

fn draw_synthetic_manage_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
) {
    let GuildPanelView::MemberSummary {
        rule_text,
        notice_text,
        ..
    } = view
    else {
        return;
    };
    let (hdr_rect, hdr_clip) = clipped_rect(root_rect, panel_clip, 12, 54, 456, ROW_HEIGHT);
    if !hdr_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("GUILD BOARDS"),
            [255, 216, 128],
            hdr_rect,
            hdr_clip,
        );
    }
    for (y, line) in [
        (76, format_board_line("Rule", rule_text)),
        (100, format_board_line("Notice", notice_text)),
    ] {
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, y, 456, ROW_HEIGHT);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(line.as_str()),
                [236, 228, 196],
                rect,
                scissor,
            );
        }
    }
    for (y, label) in [
        (KICK_ROW_Y_OFFSET, "Kick:"),
        (RULE_ROW_Y_OFFSET, "Rule:"),
        (NOTICE_ROW_Y_OFFSET, "Notice:"),
    ] {
        let (rect, scissor) = clipped_rect(root_rect, panel_clip, 12, y, 68, BTN_HEIGHT);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(label),
                [200, 208, 220],
                rect,
                scissor,
            );
        }
    }
}

fn draw_synthetic_events_tab(
    screen: &OpenScreen,
    part: &mut DrawList,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    ui: &GuildUiState,
) {
    let GuildPanelView::MemberSummary { recent_events, .. } = view else {
        return;
    };
    if recent_events.is_empty() {
        let (rect, scissor) = clipped_rect(
            root_rect,
            panel_clip,
            12,
            EVENTS_TAB_LIST_Y_OFFSET,
            456,
            ROW_HEIGHT,
        );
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
        for (row_idx, ev) in recent_events
            .iter()
            .skip(start)
            .take(MAX_EVENT_TAB_ROWS)
            .enumerate()
        {
            let (rect, scissor) = clipped_rect(
                root_rect,
                panel_clip,
                12,
                EVENTS_TAB_LIST_Y_OFFSET + (row_idx as i32) * EVENT_TAB_ROW_HEIGHT,
                456,
                EVENT_TAB_ROW_HEIGHT,
            );
            if !scissor.is_empty() {
                let line = format!("[{}] {}", ev.timestamp_or_id, ev.message);
                push_text(
                    part,
                    screen.root,
                    Arc::from(line.as_str()),
                    [228, 234, 242],
                    rect,
                    scissor,
                );
            }
        }
    }
}
/// Handles a left mouse click on the top-most unblocked Guild panel.
pub(crate) fn handle_guild_click(
    shell: &DawnUiShell,
    view: &GuildPanelView,
    cursor: PointI,
    ui: &mut GuildUiState,
) -> Option<GuildClickOutcome> {
    if shell.has_modal() {
        return None;
    }
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if !is_guild_panel_hash(screen.hash) || !shell.accepts_input(screen.id) {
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

    if screen.hash == LEGACY_GUILD_PANEL_HASH {
        return handle_legacy_guild_click(screen, root.absolute, panel_clip, view, cursor, ui);
    }

    if let Some(outcome) =
        handle_guild_sub_overlay_click(screen, root.absolute, panel_clip, cursor, ui)
    {
        return Some(outcome);
    }

    if let Some(btn) = guild_buttons(root.absolute, panel_clip, view, ui)
        .into_iter()
        .find(|b| b.scissor.contains(cursor))
    {
        return match btn.target {
            GuildButtonTarget::SelectTab(tab) => {
                ui.active_tab = tab;
                ui.active_overlay = GuildSubOverlay::None;
                ui.status_banner = None;
                Some(GuildClickOutcome::Consumed)
            }
            GuildButtonTarget::ToggleOnline => {
                ui.online_only = !ui.online_only;
                ui.roster_scroll = 0;
                Some(GuildClickOutcome::Consumed)
            }
            GuildButtonTarget::SortBy(key) => {
                ui.toggle_sort(key);
                Some(GuildClickOutcome::Consumed)
            }
            GuildButtonTarget::EventScrollUp => {
                ui.event_scroll = ui.event_scroll.saturating_sub(1);
                Some(GuildClickOutcome::Consumed)
            }
            GuildButtonTarget::EventScrollDown => {
                let total = match view {
                    GuildPanelView::MemberSummary { recent_events, .. } => recent_events.len(),
                    GuildPanelView::NotInGuild { .. } => 0,
                };
                let max_scroll = total.saturating_sub(MAX_EVENT_TAB_ROWS);
                ui.event_scroll = ui.event_scroll.saturating_add(1).min(max_scroll);
                Some(GuildClickOutcome::Consumed)
            }
            GuildButtonTarget::RefreshBase => Some(GuildClickOutcome::Action(
                GuildActionRequest::RefreshBaseInfo,
            )),
            GuildButtonTarget::RefreshRoster => {
                let req = match view {
                    GuildPanelView::MemberSummary { .. } => GuildActionRequest::QueryRosterAllRanks,
                    GuildPanelView::NotInGuild { .. } => GuildActionRequest::RefreshBaseInfo,
                };
                Some(GuildClickOutcome::Action(req))
            }
            GuildButtonTarget::RefreshEvents => Some(GuildClickOutcome::Action(
                GuildActionRequest::QueryAllEvents,
            )),
            GuildButtonTarget::Leave => {
                Some(GuildClickOutcome::Action(GuildActionRequest::LeaveGuild))
            }
            GuildButtonTarget::Kick => {
                Some(GuildClickOutcome::Action(GuildActionRequest::KickMember {
                    member_name: read_trimmed_edit(screen, GUILD_KICK_INPUT),
                }))
            }
            GuildButtonTarget::UpdateRule => {
                Some(GuildClickOutcome::Action(GuildActionRequest::UpdateRule {
                    text: read_trimmed_edit(screen, GUILD_RULE_INPUT),
                }))
            }
            GuildButtonTarget::PostNotice => {
                Some(GuildClickOutcome::Action(GuildActionRequest::PostNotice {
                    text: read_trimmed_edit(screen, GUILD_NOTICE_INPUT),
                }))
            }
            GuildButtonTarget::OpenOverlay(overlay) => {
                ui.active_overlay = overlay;
                ui.status_banner = None;
                Some(GuildClickOutcome::Consumed)
            }
            GuildButtonTarget::CloseOverlay => {
                ui.active_overlay = GuildSubOverlay::None;
                Some(GuildClickOutcome::Consumed)
            }
            GuildButtonTarget::DismissNonDestructive => {
                ui.status_banner =
                    Some("Dismiss guild is disabled on server (0x11 NO-OP)".to_owned());
                Some(GuildClickOutcome::Consumed)
            }
            GuildButtonTarget::SubmitOverlayAction
            | GuildButtonTarget::OverlaySecondaryAction
            | GuildButtonTarget::OverlaySetDutyAgent
            | GuildButtonTarget::OverlayStepDuty(_)
            | GuildButtonTarget::OverlayToggleTreasuryMode
            | GuildButtonTarget::OverlayStepAmount(_)
            | GuildButtonTarget::OverlaySelectTotemBtn(_) => Some(GuildClickOutcome::Consumed),
        };
    }

    if ui.active_tab == GuildMainTab::Members {
        if let GuildPanelView::MemberSummary { members, .. } = view {
            let rows = synthetic_roster_rows(root.absolute, panel_clip, members, ui);
            if let Some((_, _, member)) = rows
                .into_iter()
                .find(|(_, scissor, _)| scissor.contains(cursor))
            {
                return Some(GuildClickOutcome::WhisperMember(member.name));
            }
        }
    }

    None
}

/// Applies mouse-wheel scrollback on the Members or Events tab when the Guild panel is topmost.
pub(crate) fn handle_guild_scroll(
    shell: &DawnUiShell,
    view: &GuildPanelView,
    cursor: PointI,
    delta_y: f32,
    ui: &mut GuildUiState,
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
    if !is_guild_panel_hash(screen.hash) || !shell.accepts_input(screen.id) {
        return false;
    }
    let Some(root) = screen.tree.widget(screen.root) else {
        return false;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return false;
    }
    let GuildPanelView::MemberSummary {
        members,
        recent_events,
        ..
    } = view
    else {
        return false;
    };
    let steps = delta_y.round() as i32;
    if steps == 0 {
        return false;
    }
    match ui.active_tab {
        GuildMainTab::Members => {
            let visible = if screen.hash == LEGACY_GUILD_PANEL_HASH {
                (legacy_list_member_rect(screen, root.absolute).height / ROW_HEIGHT).max(1) as usize
            } else {
                ROSTER_VISIBLE_ROWS
            };
            let total =
                filter_and_sort_members(members, ui.online_only, ui.sort_key, ui.sort_ascending)
                    .len();
            let max_scroll = total.saturating_sub(visible);
            let prev = ui.roster_scroll.min(max_scroll);
            ui.roster_scroll = if steps > 0 {
                prev.saturating_sub(steps as usize)
            } else {
                prev.saturating_add((-steps) as usize).min(max_scroll)
            };
            ui.roster_scroll != prev
        }
        GuildMainTab::Events => {
            let max_scroll = recent_events.len().saturating_sub(MAX_EVENT_TAB_ROWS);
            let prev = ui.event_scroll.min(max_scroll);
            ui.event_scroll = if steps > 0 {
                prev.saturating_sub(steps as usize)
            } else {
                prev.saturating_add((-steps) as usize).min(max_scroll)
            };
            ui.event_scroll != prev
        }
        GuildMainTab::Overview | GuildMainTab::Manage => false,
    }
}
