use jx2_social::{GuildActionRequest, GuildPanelView, GuildTotemView};
use jx2_ui::{DawnUiShell, DrawList, OpenScreen, PointI, RectI, ScreenId, WidgetFlags, WndClass};

use super::super::ui_helpers::set_widget_edit;
use super::layout::set_widget_text_class;
use super::{
    display_or_empty, draw_widget_value, format_opt, is_tong_subscreen_hash,
    legacy_guild_widget_hits, read_trimmed_edit, GuildClickOutcome, GuildUiState,
    LEGACY_TONG_ATTRIBUTES_HASH, LEGACY_TONG_CREATE_CONFIRM_HASH, LEGACY_TONG_CREATE_SHEET_HASH,
    LEGACY_TONG_GET_STRING_HASH, LEGACY_TONG_MELEE_HASH, LEGACY_TONG_UPDATE_TITLE_NAME_HASH,
};
use crate::minimap::set_widget_button;
pub(crate) fn bind_legacy_tong_subscreen_widgets(screen: &mut OpenScreen) {
    if !is_tong_subscreen_hash(screen.hash) {
        return;
    }
    if let Some(id) = screen.tree.find("Main") {
        if let Some(w) = screen.tree.widget_mut(id) {
            if w.class == WndClass::WndWindow {
                w.class = WndClass::WndImage;
            }
            w.flags
                .remove(WidgetFlags::DUMMY | WidgetFlags::DATA_SECTION);
        }
    }
    match screen.hash {
        LEGACY_TONG_CREATE_SHEET_HASH => {
            set_widget_edit(screen, "Input", "8", false, None);
            set_widget_edit(screen, "MsgBox", "128", false, None);
            for btn in ["BtnDone", "BtnCancel", "BtnClose", "BtnHelp"] {
                set_widget_button(screen, btn, None);
            }
        }
        LEGACY_TONG_CREATE_CONFIRM_HASH => {
            for btn in ["BtnDone", "BtnCancel", "BtnClose", "BtnHelp"] {
                set_widget_button(screen, btn, None);
            }
            set_widget_text_class(screen, "TextExplain", true);
        }
        LEGACY_TONG_ATTRIBUTES_HASH => {
            set_widget_button(screen, "BtnAddTongMemberRequest", None);
            for idx in 0..7 {
                set_widget_text_class(screen, &format!("TxtAttributeValue_{idx}"), true);
            }
        }
        LEGACY_TONG_GET_STRING_HASH => {
            set_widget_text_class(screen, "Title", false);
            set_widget_edit(screen, "StringInput", "32", false, None);
            set_widget_button(screen, "OkBtn", None);
            set_widget_button(screen, "CancelBtn", None);
        }
        LEGACY_TONG_UPDATE_TITLE_NAME_HASH => {
            set_widget_edit(screen, "Input", "6", false, None);
            if let Some(id) = screen.tree.find("InputTitle") {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.class = WndClass::WndText;
                    w.flags.insert(WidgetFlags::PENETRABLE);
                    w.flags.remove(WidgetFlags::INTERACTIVE);
                }
            }
            for btn in ["BtnDone", "BtnCancel"] {
                set_widget_button(screen, btn, None);
            }
        }
        LEGACY_TONG_MELEE_HASH => {
            set_widget_button(screen, "btnClose", None);
            set_widget_text_class(screen, "txtTitle", true);
        }
        _ => {}
    }
}

pub(crate) fn draw_tong_subscreen_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &GuildPanelView,
    _totem_view: &GuildTotemView,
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
    match screen.hash {
        LEGACY_TONG_ATTRIBUTES_HASH => {
            let (name, level) = match view {
                GuildPanelView::MemberSummary {
                    tong_name, level, ..
                } => (tong_name.as_str(), format_opt(*level)),
                GuildPanelView::NotInGuild { .. } => ("-", "-".to_owned()),
            };
            draw_widget_value(part, screen, panel_clip, "TxtAttributeValue_0", name);
            draw_widget_value(part, screen, panel_clip, "TxtAttributeValue_1", &level);
            for idx in 2..7 {
                draw_widget_value(
                    part,
                    screen,
                    panel_clip,
                    &format!("TxtAttributeValue_{idx}"),
                    "-",
                );
            }
        }
        LEGACY_TONG_CREATE_CONFIRM_HASH => {
            let summary = format!(
                "Name: {} | Declaration: {}",
                display_or_empty(&ui.draft_tong_name),
                display_or_empty(&ui.draft_declaration),
            );
            draw_widget_value(part, screen, panel_clip, "ListMember", &summary);
            draw_widget_value(part, screen, panel_clip, "TextExplain", &summary);
        }
        LEGACY_TONG_MELEE_HASH => {
            draw_widget_value(part, screen, panel_clip, "txtTitle", "Guild Melee Ranking");
        }
        LEGACY_TONG_UPDATE_TITLE_NAME_HASH => {
            draw_widget_value(
                part,
                screen,
                panel_clip,
                "RoleNameValue",
                &ui.draft_target_name,
            );
            draw_widget_value(
                part,
                screen,
                panel_clip,
                "TitleNameValue",
                &ui.draft_duty.clamp(1, 6).to_string(),
            );
        }
        _ => {}
    }
}

pub(crate) fn handle_tong_subscreen_click(
    shell: &DawnUiShell,
    cursor: PointI,
    ui: &mut GuildUiState,
) -> Option<(ScreenId, GuildClickOutcome)> {
    if shell.has_modal() {
        return None;
    }
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if !is_tong_subscreen_hash(screen.hash) || !shell.accepts_input(screen.id) {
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

    let outcome = match screen.hash {
        LEGACY_TONG_CREATE_SHEET_HASH => {
            if legacy_guild_widget_hits(screen, panel_clip, "BtnDone", cursor, true) {
                let tong_name = read_trimmed_edit(screen, "Input");
                let declaration = read_trimmed_edit(screen, "MsgBox");
                ui.draft_tong_name = tong_name.clone();
                ui.draft_declaration = declaration.clone();
                GuildClickOutcome::Action(GuildActionRequest::CreateTong {
                    tong_name,
                    faction_or_title: String::new(),
                    declaration,
                })
            } else if legacy_guild_widget_hits(screen, panel_clip, "BtnCancel", cursor, true)
                || legacy_guild_widget_hits(screen, panel_clip, "BtnClose", cursor, true)
            {
                GuildClickOutcome::Consumed
            } else {
                return None;
            }
        }
        LEGACY_TONG_CREATE_CONFIRM_HASH => {
            if legacy_guild_widget_hits(screen, panel_clip, "BtnDone", cursor, true) {
                GuildClickOutcome::Action(GuildActionRequest::CreateTong {
                    tong_name: ui.draft_tong_name.clone(),
                    faction_or_title: String::new(),
                    declaration: ui.draft_declaration.clone(),
                })
            } else if legacy_guild_widget_hits(screen, panel_clip, "BtnCancel", cursor, true)
                || legacy_guild_widget_hits(screen, panel_clip, "BtnClose", cursor, true)
            {
                GuildClickOutcome::Consumed
            } else {
                return None;
            }
        }
        LEGACY_TONG_UPDATE_TITLE_NAME_HASH => {
            if legacy_guild_widget_hits(screen, panel_clip, "BtnDone", cursor, true) {
                GuildClickOutcome::Action(GuildActionRequest::ModifyMemberTitle {
                    member_name: ui.draft_target_name.clone(),
                    new_title: read_trimmed_edit(screen, "Input"),
                    param1: ui.draft_duty.clamp(1, 6),
                    param2: 0,
                })
            } else if legacy_guild_widget_hits(screen, panel_clip, "BtnCancel", cursor, true) {
                GuildClickOutcome::Consumed
            } else {
                return None;
            }
        }
        LEGACY_TONG_GET_STRING_HASH => {
            if legacy_guild_widget_hits(screen, panel_clip, "OkBtn", cursor, true) {
                ui.draft_title = read_trimmed_edit(screen, "StringInput");
                GuildClickOutcome::Consumed
            } else if legacy_guild_widget_hits(screen, panel_clip, "CancelBtn", cursor, true) {
                GuildClickOutcome::Consumed
            } else {
                return None;
            }
        }
        LEGACY_TONG_MELEE_HASH => {
            if legacy_guild_widget_hits(screen, panel_clip, "btnClose", cursor, true) {
                GuildClickOutcome::Consumed
            } else {
                return None;
            }
        }
        LEGACY_TONG_ATTRIBUTES_HASH => {
            if legacy_guild_widget_hits(screen, panel_clip, "BtnAddTongMemberRequest", cursor, true)
            {
                GuildClickOutcome::Action(GuildActionRequest::QueryTongInfoList {
                    start_index: 0,
                    count: 20,
                })
            } else if legacy_guild_widget_hits(screen, panel_clip, "BtnClose", cursor, true) {
                GuildClickOutcome::Consumed
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some((screen.id, outcome))
}
