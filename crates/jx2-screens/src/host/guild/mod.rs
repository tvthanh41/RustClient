use std::sync::Arc;

use jx2_social::{
    filter_and_sort_members, GuildActionError, GuildActionRequest, GuildMemberSortKey,
    GuildMemberView,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::{DrawList, OpenScreen, PointI, RectI, WidgetFlags, WidgetId};

use super::ui_helpers::{clipped_rect, push_text};

mod layout;
mod legacy_panel;
mod sub_overlay;
mod synthetic_panel;
#[cfg(test)]
mod tests;
mod tong_subscreen;

pub(crate) use layout::{
    bind_legacy_guild_widgets, compose_legacy_guild_layout, guild_panel_layout,
    sync_guild_edit_visibility, sync_legacy_online_checkbox,
};
pub(crate) use synthetic_panel::{draw_guild_overlay, handle_guild_click, handle_guild_scroll};
pub(crate) use tong_subscreen::{
    bind_legacy_tong_subscreen_widgets, draw_tong_subscreen_overlay, handle_tong_subscreen_click,
};

pub(crate) const GUILD_PANEL_HASH: u32 = 0x4A58_350E;
pub const LEGACY_GUILD_PANEL_HASH: u32 = 0xf428_b83a;
pub(crate) const LEGACY_GUILD_TAB_HASHES: [u32; 4] =
    [0x1dd8_769d, 0xc568_dd1f, 0x3116_72b3, 0x8ab9_408f];
pub const LEGACY_TONG_MELEE_HASH: u32 = 0x8f82_d309; // 帮派大乱斗排名.ini
pub const LEGACY_TONG_CREATE_SHEET_HASH: u32 = 0xc8c1_573c; // 帮会创建单.ini
pub const LEGACY_TONG_CREATE_CONFIRM_HASH: u32 = 0xee5d_918d; // 帮会创建确认单.ini
pub const LEGACY_TONG_ATTRIBUTES_HASH: u32 = 0xf9b8_9e74; // 帮会属性查看单.ini
pub const LEGACY_TONG_GET_STRING_HASH: u32 = 0x64ef_b63d; // 输入字串界面2.ini
pub const LEGACY_TONG_UPDATE_TITLE_NAME_HASH: u32 = 0x3d9b_1bbc; // 帮会名称修改单.ini
pub(crate) const LEGACY_TONG_SUBSCREEN_HASHES: [u32; 6] = [
    LEGACY_TONG_MELEE_HASH,
    LEGACY_TONG_CREATE_SHEET_HASH,
    LEGACY_TONG_CREATE_CONFIRM_HASH,
    LEGACY_TONG_ATTRIBUTES_HASH,
    LEGACY_TONG_GET_STRING_HASH,
    LEGACY_TONG_UPDATE_TITLE_NAME_HASH,
];

pub(crate) const fn is_tong_subscreen_hash(hash: u32) -> bool {
    matches!(
        hash,
        LEGACY_TONG_MELEE_HASH
            | LEGACY_TONG_CREATE_SHEET_HASH
            | LEGACY_TONG_CREATE_CONFIRM_HASH
            | LEGACY_TONG_ATTRIBUTES_HASH
            | LEGACY_TONG_GET_STRING_HASH
            | LEGACY_TONG_UPDATE_TITLE_NAME_HASH
    )
}
pub(crate) const GUILD_KICK_INPUT: &str = "InputKickTarget";
pub(crate) const GUILD_RULE_INPUT: &str = "InputRule";
pub(crate) const GUILD_NOTICE_INPUT: &str = "InputNotice";
pub(crate) const LEGACY_GUILD_KICK_INPUT: &str = "Tab0/InputKickTarget";
pub(crate) const LEGACY_GUILD_RULE_INPUT: &str = "Tab2/MsgBox";
pub(crate) const LEGACY_GUILD_NOTICE_INPUT: &str = "Tab0/MsgBox";

pub(crate) const SCRIPT_GUILD_CLOSE: &str = "GuildClose()";
pub(crate) const SCRIPT_GUILD_TAB_0: &str = "GuildTab(0)";
pub(crate) const SCRIPT_GUILD_TAB_1: &str = "GuildTab(1)";
pub(crate) const SCRIPT_GUILD_TAB_2: &str = "GuildTab(2)";
pub(crate) const SCRIPT_GUILD_TAB_3: &str = "GuildTab(3)";

pub(crate) const fn is_guild_panel_hash(hash: u32) -> bool {
    matches!(hash, GUILD_PANEL_HASH | LEGACY_GUILD_PANEL_HASH)
}

pub(crate) fn guild_kick_input_name(hash: u32) -> &'static str {
    if hash == LEGACY_GUILD_PANEL_HASH {
        LEGACY_GUILD_KICK_INPUT
    } else {
        GUILD_KICK_INPUT
    }
}

pub(crate) fn guild_rule_input_name(hash: u32) -> &'static str {
    if hash == LEGACY_GUILD_PANEL_HASH {
        LEGACY_GUILD_RULE_INPUT
    } else {
        GUILD_RULE_INPUT
    }
}

pub(crate) fn guild_notice_input_name(hash: u32) -> &'static str {
    if hash == LEGACY_GUILD_PANEL_HASH {
        LEGACY_GUILD_NOTICE_INPUT
    } else {
        GUILD_NOTICE_INPUT
    }
}

const MAX_OVERVIEW_EVENTS: usize = 2;
const MAX_EVENT_TAB_ROWS: usize = 20;
const ROW_HEIGHT: i32 = 16;
const COMPACT_ROW_HEIGHT: i32 = 14;
const EVENT_TAB_ROW_HEIGHT: i32 = 12;

const HEADER_Y_OFFSET: i32 = 6;
const TAB_BAR_Y_OFFSET: i32 = 28;
const TAB_BAR_HEIGHT: i32 = 18;
const IDENTITY_Y_OFFSET: i32 = 48;
const TELEMETRY_Y_OFFSET: i32 = 64;
const BOARD_RULE_Y_OFFSET: i32 = 80;
const BOARD_NOTICE_Y_OFFSET: i32 = 95;
const EVENTS_HDR_Y_OFFSET: i32 = 111;
const EVENTS_Y_OFFSET: i32 = 126;

const ROSTER_TOOLBAR_Y_OFFSET: i32 = 50;
const ROSTER_HEADER_Y_OFFSET: i32 = 74;
const ROSTER_LIST_Y_OFFSET: i32 = 98;
const ROSTER_VISIBLE_ROWS: usize = 12;

const EVENTS_TAB_TOOLBAR_Y_OFFSET: i32 = 50;
const EVENTS_TAB_LIST_Y_OFFSET: i32 = 74;

const ONLINE_COLOR: [u8; 3] = [246, 246, 246];
const OFFLINE_COLOR: [u8; 3] = [140, 140, 140];
const ACTIVE_TAB_COLOR: [u8; 3] = [255, 243, 1];

const KICK_ROW_Y_OFFSET: i32 = 156;
const RULE_ROW_Y_OFFSET: i32 = 182;
const NOTICE_ROW_Y_OFFSET: i32 = 208;
const INPUT_X_OFFSET: i32 = 84;
const INPUT_WIDTH: i32 = 274;
const INPUT_HEIGHT: i32 = 20;
const ROW_BTN_X_OFFSET: i32 = 366;
const ROW_BTN_WIDTH: i32 = 102;
const BTN_HEIGHT: i32 = 22;

const BTN_ROW1_Y_OFFSET: i32 = 238;
const BTN_ROW2_Y_OFFSET: i32 = 264;
const NOTICE_Y_OFFSET: i32 = 294;
const BANNER_Y_OFFSET: i32 = 318;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum GuildMainTab {
    #[default]
    Overview,
    Members,
    Manage,
    Events,
}

impl GuildMainTab {
    pub(crate) fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Overview,
            1 => Self::Members,
            2 => Self::Manage,
            _ => Self::Events,
        }
    }

    pub(crate) const fn as_index(self) -> usize {
        match self {
            Self::Overview => 0,
            Self::Members => 1,
            Self::Manage => 2,
            Self::Events => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GuildClickOutcome {
    Consumed,
    Action(GuildActionRequest),
    WhisperMember(String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum GuildSubOverlay {
    #[default]
    None,
    Create,
    Appoint,
    Demise,
    Title,
    Operation,
    Permissions,
    Salary,
    Totem,
}

#[derive(Debug)]
pub(crate) struct GuildUiState {
    pub active_tab: GuildMainTab,
    pub sort_key: GuildMemberSortKey,
    pub sort_ascending: bool,
    pub online_only: bool,
    pub roster_scroll: usize,
    pub event_scroll: usize,
    pub initial_sync_sent: bool,
    pub status_banner: Option<String>,
    pub active_overlay: GuildSubOverlay,
    pub last_base_refresh_epoch: u64,
    pub draft_tong_name: String,
    pub draft_faction_or_title: String,
    pub draft_declaration: String,
    pub draft_target_name: String,
    pub draft_title: String,
    pub draft_duty: u32,
    pub draft_right_mask: u32,
    pub draft_amount: u32,
    pub draft_treasury_withdraw: bool,
    pub draft_totem_btn_id: u32,
}

impl Default for GuildUiState {
    fn default() -> Self {
        Self {
            active_tab: GuildMainTab::Overview,
            sort_key: GuildMemberSortKey::Name,
            sort_ascending: true,
            online_only: false,
            roster_scroll: 0,
            event_scroll: 0,
            initial_sync_sent: false,
            status_banner: None,
            active_overlay: GuildSubOverlay::None,
            last_base_refresh_epoch: 0,
            draft_tong_name: String::new(),
            draft_faction_or_title: String::new(),
            draft_declaration: String::new(),
            draft_target_name: String::new(),
            draft_title: String::new(),
            draft_duty: 3,
            draft_right_mask: 0,
            draft_amount: 1000,
            draft_treasury_withdraw: false,
            draft_totem_btn_id: 0,
        }
    }
}

impl GuildUiState {
    pub(crate) fn reset_panel_state(&mut self) {
        let initial_sync_sent = self.initial_sync_sent;
        *self = Self {
            initial_sync_sent,
            ..Self::default()
        };
    }

    pub(crate) fn toggle_sort(&mut self, key: GuildMemberSortKey) {
        if self.sort_key == key {
            self.sort_ascending = !self.sort_ascending;
        } else {
            self.sort_key = key;
            self.sort_ascending =
                matches!(key, GuildMemberSortKey::Name | GuildMemberSortKey::Title);
        }
        self.roster_scroll = 0;
    }
}

enum GuildButtonTarget {
    SelectTab(GuildMainTab),
    RefreshBase,
    RefreshRoster,
    RefreshEvents,
    ToggleOnline,
    SortBy(GuildMemberSortKey),
    EventScrollUp,
    EventScrollDown,
    Leave,
    Kick,
    UpdateRule,
    PostNotice,
    OpenOverlay(GuildSubOverlay),
    CloseOverlay,
    DismissNonDestructive,
    SubmitOverlayAction,
    OverlaySecondaryAction,
    OverlaySetDutyAgent,
    OverlayStepDuty(i32),
    OverlayToggleTreasuryMode,
    OverlayStepAmount(i32),
    OverlaySelectTotemBtn(u32),
}

struct GuildButton {
    label: &'static str,
    target: GuildButtonTarget,
    rect: RectI,
    scissor: RectI,
    highlighted: bool,
}

/// Formats a client-side guild action error into a user-visible status banner.
pub(crate) fn format_guild_error(err: GuildActionError) -> String {
    match err {
        GuildActionError::Disconnected => "Disconnected: cannot send guild command".to_owned(),
        GuildActionError::NotInGuild => "Not currently in a guild".to_owned(),
        GuildActionError::AlreadyInGuild => "Already in a guild".to_owned(),
        GuildActionError::EmptyInput => "Input cannot be empty".to_owned(),
        GuildActionError::InputTooLong => "Input exceeds maximum guild text length".to_owned(),
        GuildActionError::InvalidTarget => "Invalid guild target".to_owned(),
        GuildActionError::InvalidAmount => "Invalid treasury amount (1..=5,000,000)".to_owned(),
        GuildActionError::InvalidDuty => "Invalid guild duty rank (1..=6)".to_owned(),
        GuildActionError::RefreshCooldown { .. } => {
            "Không thể làm mới nhiều lần, xin đợi 1 phút!".to_owned()
        }
        GuildActionError::Unsupported(label) => format!("Unsupported action: {label}"),
    }
}

fn push_button(
    out: &mut Vec<GuildButton>,
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
    label: &'static str,
    target: GuildButtonTarget,
    highlighted: bool,
) {
    let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
    if !scissor.is_empty() {
        out.push(GuildButton {
            label,
            target,
            rect,
            scissor,
            highlighted,
        });
    }
}

fn format_member_count(online: usize, population: Option<u32>, members_empty: bool) -> String {
    if members_empty {
        format_opt(population)
    } else {
        format!("{online}/{}", format_opt(population))
    }
}

fn format_member_row(member: &GuildMemberView) -> String {
    let title = if member.title.is_empty() {
        "-"
    } else {
        member.title.as_str()
    };
    format!(
        "{} | Lv.{} | {} | {}",
        member.name, member.level, title, member.contribution
    )
}

fn format_board_line(prefix: &str, text: &str) -> String {
    let body = if text.is_empty() { "-" } else { text };
    format!("{prefix}: {body}")
}

fn legacy_list_member_rect(screen: &OpenScreen, root_rect: RectI) -> RectI {
    screen
        .tree
        .find("Tab1/ListMember")
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
        .filter(|r| r.width > 0 && r.height > 0)
        .unwrap_or_else(|| RectI::new(root_rect.x + 13, root_rect.y + 87, 555, 240))
}

fn legacy_roster_rows(
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
    members: &[GuildMemberView],
    ui: &GuildUiState,
) -> (RectI, Vec<(RectI, RectI, GuildMemberView)>) {
    let list_rect = legacy_list_member_rect(screen, root_rect);
    let visible_rows = (list_rect.height / ROW_HEIGHT).max(1) as usize;
    let sorted = filter_and_sort_members(members, ui.online_only, ui.sort_key, ui.sort_ascending);
    let max_scroll = sorted.len().saturating_sub(visible_rows);
    let start = ui.roster_scroll.min(max_scroll);
    let mut rows = Vec::new();
    for (row_idx, member) in sorted
        .into_iter()
        .skip(start)
        .take(visible_rows)
        .enumerate()
    {
        let rect = RectI::new(
            list_rect.x + 4,
            list_rect.y + (row_idx as i32) * ROW_HEIGHT,
            (list_rect.width - 8).max(1),
            ROW_HEIGHT,
        );
        let scissor = rect.intersect(&list_rect).intersect(&panel_clip);
        if !scissor.is_empty() {
            rows.push((rect, scissor, member));
        }
    }
    (list_rect, rows)
}

fn synthetic_roster_rows(
    root: RectI,
    panel_clip: RectI,
    members: &[GuildMemberView],
    ui: &GuildUiState,
) -> Vec<(RectI, RectI, GuildMemberView)> {
    let sorted = filter_and_sort_members(members, ui.online_only, ui.sort_key, ui.sort_ascending);
    let max_scroll = sorted.len().saturating_sub(ROSTER_VISIBLE_ROWS);
    let start = ui.roster_scroll.min(max_scroll);
    let mut rows = Vec::new();
    for (row_idx, member) in sorted
        .into_iter()
        .skip(start)
        .take(ROSTER_VISIBLE_ROWS)
        .enumerate()
    {
        let (rect, scissor) = clipped_rect(
            root,
            panel_clip,
            12,
            ROSTER_LIST_Y_OFFSET + (row_idx as i32) * ROW_HEIGHT,
            456,
            ROW_HEIGHT,
        );
        if !scissor.is_empty() {
            rows.push((rect, scissor, member));
        }
    }
    rows
}

fn legacy_tab3_buttons(root: RectI, panel_clip: RectI, in_guild: bool) -> Vec<GuildButton> {
    let mut buttons = Vec::new();
    if in_guild {
        push_button(
            &mut buttons,
            root,
            panel_clip,
            (16, 62, 136, 20),
            "Làm mới nhật ký",
            GuildButtonTarget::RefreshEvents,
            false,
        );
        push_button(
            &mut buttons,
            root,
            panel_clip,
            (470, 62, 44, 20),
            "Up",
            GuildButtonTarget::EventScrollUp,
            false,
        );
        push_button(
            &mut buttons,
            root,
            panel_clip,
            (520, 62, 46, 20),
            "Down",
            GuildButtonTarget::EventScrollDown,
            false,
        );
    }
    buttons
}

fn draw_button_box(part: &mut DrawList, root_widget: WidgetId, btn: &GuildButton) {
    let (fill, border, text_color) = if btn.highlighted {
        ([46, 56, 74, 240], [200, 186, 96, 255], ACTIVE_TAB_COLOR)
    } else {
        ([32, 42, 58, 230], [100, 114, 136, 255], [236, 240, 244])
    };
    append_solid_box(part, root_widget, btn.rect, fill, border, btn.scissor);
    push_text(
        part,
        root_widget,
        Arc::from(btn.label),
        text_color,
        btn.rect,
        btn.scissor,
    );
}

fn format_opt<T: std::fmt::Display>(val: Option<T>) -> String {
    val.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

fn draw_edit_backdrop(
    bg: &mut DrawList,
    screen: &OpenScreen,
    name: &str,
    fallback_y: i32,
    root: RectI,
    panel_clip: RectI,
) {
    let edit_id = screen.tree.find(name);
    let rect = edit_id
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
        .unwrap_or_else(|| {
            RectI::new(
                root.x + INPUT_X_OFFSET,
                root.y + fallback_y,
                INPUT_WIDTH,
                INPUT_HEIGHT,
            )
        });
    let clip = rect.intersect(&panel_clip);
    if clip.is_empty() {
        return;
    }
    let focused = edit_id.is_some() && screen.edits().focused() == edit_id;
    let (fill, border) = if focused {
        ([20, 26, 36, 235], [140, 180, 240, 255])
    } else {
        ([14, 18, 26, 210], [88, 100, 120, 255])
    };
    append_solid_box(bg, edit_id.unwrap_or(screen.root), rect, fill, border, clip);
}

fn draw_widget_value(
    part: &mut DrawList,
    screen: &OpenScreen,
    panel_clip: RectI,
    name: &str,
    val: &str,
) {
    if let Some(rect) = screen
        .tree
        .find(name)
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
    {
        let clip = rect.intersect(&panel_clip);
        if !clip.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(val),
                [220, 232, 240],
                rect,
                clip,
            );
        }
    }
}

fn read_trimmed_edit(screen: &OpenScreen, widget_name: &str) -> String {
    screen
        .tree
        .find(widget_name)
        .map(|id| screen.edit_value(id).trim().to_owned())
        .unwrap_or_default()
}

fn is_legacy_widget_visible(screen: &OpenScreen, mut id: WidgetId) -> bool {
    while let Some(w) = screen.tree.widget(id) {
        if w.flags.intersects(WidgetFlags::HIDDEN | WidgetFlags::DUMMY) {
            return false;
        }
        let Some(parent) = w.parent else {
            return true;
        };
        id = parent;
    }
    false
}

fn legacy_guild_widget_hits(
    screen: &OpenScreen,
    panel_clip: RectI,
    name: &str,
    cursor: PointI,
    require_enabled: bool,
) -> bool {
    let Some(id) = screen.tree.find(name) else {
        return false;
    };
    let Some(w) = screen.tree.widget(id) else {
        return false;
    };
    if require_enabled && w.flags.contains(WidgetFlags::DISABLED) {
        return false;
    }
    is_legacy_widget_visible(screen, id) && w.absolute.intersect(&panel_clip).contains(cursor)
}

fn display_or_empty(value: &str) -> &str {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        "(empty)"
    } else {
        trimmed
    }
}
