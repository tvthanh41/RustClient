use std::sync::Arc;

use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use jx2_social::{
    filter_and_sort_members, GuildActionError, GuildActionRequest, GuildMemberSortKey,
    GuildMemberView, GuildNoticeKind, GuildPanelView,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

pub(crate) const GUILD_PANEL_HASH: u32 = 0x4A58_350E;
pub const LEGACY_GUILD_PANEL_HASH: u32 = 0xf428_b83a;
pub(crate) const LEGACY_GUILD_TAB_HASHES: [u32; 4] =
    [0x1dd8_769d, 0xc568_dd1f, 0x3116_72b3, 0x8ab9_408f];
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

const GUILD_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=40\n\
Width=480\n\
Height=360\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=12\n\
Top=8\n\
Width=100\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=GUILD\n\
\n\
[InputKickTarget]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=84\n\
Top=157\n\
Width=274\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=31\n\
$Text=\n\
\n\
[InputRule]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=84\n\
Top=183\n\
Width=274\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=128\n\
$Text=\n\
\n\
[InputNotice]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=84\n\
Top=209\n\
Width=274\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=128\n\
$Text=\n";

/// Builds the layout document for the Guild overview panel (`GUILD_PANEL_HASH`).
pub(crate) fn guild_panel_layout() -> LayoutDoc {
    parse_layout(GUILD_PANEL_INI, GUILD_PANEL_HASH)
}

fn find_section_ci(doc: &LayoutDoc, name: &str) -> Option<usize> {
    doc.sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
}

const LEGACY_UNSUPPORTED_GUILD_BUTTONS: [(&str, &str); 13] = [
    ("Tab0/BtnTongAgent", "Appoint"),
    ("Tab0/BtnTongDemise", "Demise"),
    ("Tab0/BtnTongMemberRemove", "Dismiss"),
    ("Tab1/BtnTongTitle", "Title"),
    ("Tab1/BtnOperation", "Operation"),
    ("Tab2/BtnUpdateLimit", "Permissions"),
    ("Tab3/BtnChangeTotem", "Totem"),
    ("Tab3/BtnShop", "Treasury"),
    ("Tab3/btnHandinMaterial_0", "TotemMaterial"),
    ("Tab3/btnHandinMaterial_1", "TotemMaterial"),
    ("Tab3/btnHandinMaterial_2", "TotemMaterial"),
    ("Tab3/btnHandinMaterial_3", "TotemMaterial"),
    ("Tab3/btnHandinMaterial_4", "TotemMaterial"),
];

fn set_widget_edit(screen: &mut OpenScreen, name: &str, max_len: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        w.class = WndClass::WndEdit;
        w.flags.insert(WidgetFlags::INTERACTIVE);
        w.flags.remove(WidgetFlags::DUMMY);
        w.props.insert("Font", RawValue::text("12"));
        w.props.insert("Color", RawValue::text("255,255,255"));
        w.props.insert("MaxLen", RawValue::text(max_len));
    }
    screen.clear_edit(id);
}

/// Composes `0xf428b83a` (`KUiTongManageMain`) with its 4 child tab layouts (`0x1dd8769d`, `0xc568dd1f`, `0x311672b3`, `0x8ab9408f`).
pub(crate) fn compose_legacy_guild_layout(frame: &LayoutDoc, tabs: [&LayoutDoc; 4]) -> LayoutDoc {
    let mut doc = frame.clone();
    doc.hash = LEGACY_GUILD_PANEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    let Some(frame_main) = find_section_ci(&doc, "Main").or(doc.root) else {
        return doc;
    };

    for (tab_idx, tab_doc) in tabs.iter().enumerate() {
        let offset = doc.sections.len();
        let tab_main = find_section_ci(tab_doc, "Main").or(tab_doc.root);
        let prefix = format!("Tab{tab_idx}/");
        for (i, sec) in tab_doc.sections.iter().enumerate() {
            let mut cloned = sec.clone();
            cloned.name = format!("{prefix}{}", cloned.name).into();
            if Some(i) == tab_main {
                cloned.parent_index = Some(frame_main);
                cloned.implicit_parent = false;
            } else {
                cloned.parent_index = cloned
                    .parent_index
                    .or(tab_main)
                    .map(|p| offset + p)
                    .or(Some(frame_main));
                cloned.implicit_parent = false;
            }
            doc.sections.push(cloned);
        }
        if tab_idx == 0 {
            let extra = parse_layout(
                b"[Tab0/InputKickTarget]\n._WndType=WndEdit\nLeft=360\nTop=284\nWidth=140\nHeight=19\nFont=12\nColor=255,255,255\nMaxLen=31\n$Text=\n",
                0,
            );
            if let Some(mut sec) = extra.sections.into_iter().next() {
                sec.parent_index = tab_main.map(|p| offset + p).or(Some(frame_main));
                sec.implicit_parent = false;
                doc.sections.push(sec);
            }
        }
    }

    doc.root = Some(frame_main);
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("MainTitle")
            || sec.name.eq_ignore_ascii_case("Tab1/txtTongLevelTitle")
        {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

/// Binds legacy Guild frame + tab widgets, edits, and disabled states on `0xf428b83a`.
pub(crate) fn bind_legacy_guild_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_GUILD_PANEL_HASH {
        return;
    }
    for img_name in ["Main", "Tab0/Main", "Tab1/Main", "Tab2/Main", "Tab3/Main"] {
        if let Some(id) = screen.tree.find(img_name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
    }
    set_widget_button(screen, "BtnClose", Some(SCRIPT_GUILD_CLOSE));
    set_widget_button(screen, "BtnHelp", None);
    for (idx, script) in [
        SCRIPT_GUILD_TAB_0,
        SCRIPT_GUILD_TAB_1,
        SCRIPT_GUILD_TAB_2,
        SCRIPT_GUILD_TAB_3,
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!("BtnTongMainPad_{idx}");
        set_widget_button(screen, &name, Some(script));
        if let Some(id) = screen.tree.find(&name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("CheckBox", RawValue::text("1"));
            }
            screen.set_button_checked(id, idx == 0);
        }
    }
    set_widget_edit(screen, LEGACY_GUILD_KICK_INPUT, "31");
    set_widget_edit(screen, LEGACY_GUILD_NOTICE_INPUT, "128");
    set_widget_edit(screen, LEGACY_GUILD_RULE_INPUT, "128");
    for btn in [
        "Tab0/BtnUpdateMsg",
        "Tab0/BtnTongKick",
        "Tab0/BtnTongExit",
        "Tab1/BtnRefresh",
        "Tab1/BtnName",
        "Tab1/BtnLevel",
        "Tab1/BtnTitle",
        "Tab1/BtnFaction",
        "Tab2/BtnUpdateMsg",
    ] {
        set_widget_button(screen, btn, None);
    }
    set_widget_button(screen, "Tab1/BtnOnLine", None);
    if let Some(id) = screen.tree.find("Tab1/BtnOnLine") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("CheckBox", RawValue::text("1"));
        }
        screen.set_button_checked(id, false);
    }
    for (btn, _) in LEGACY_UNSUPPORTED_GUILD_BUTTONS {
        set_widget_button(screen, btn, None);
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.insert(WidgetFlags::DISABLED);
            }
        }
    }
    for placeholder in [
        "Tab0/TxtTongMemberObj_1",
        "Tab0/TxtTongMemberObj_2",
        "Tab1/TextGXD",
        "Tab1/BtnUpdateTitleName",
    ] {
        hide_widget(screen, placeholder);
    }
    for text_name in [
        "Tab0/TxtTongMemberCount",
        "Tab1/TxtTongMemberCount",
        "Tab1/txtTongLevel",
        "Tab1/txtTongCash",
        "Tab1/txtLiveness",
    ] {
        if let Some(id) = screen.tree.find(text_name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("$Text", RawValue::text(""));
            }
        }
    }
    strip_missing_sprites(screen, sprite_exists);
}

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

/// Synchronizes visibility, focus, and draft text of the guild edit widgets and legacy tabs.
pub(crate) fn sync_guild_edit_visibility(
    shell: &mut DawnUiShell,
    in_guild: bool,
    active_tab: GuildMainTab,
) {
    let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| is_guild_panel_hash(s.hash))
    else {
        return;
    };

    if screen.hash == LEGACY_GUILD_PANEL_HASH {
        if let Some(id) = screen.tree.find("MainTitle") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, in_guild);
            }
        }
        let clamped_tab = active_tab.as_index();
        for idx in 0..4 {
            if let Some(id) = screen.tree.find(&format!("Tab{idx}/Main")) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, idx != clamped_tab);
                }
            }
            if let Some(id) = screen.tree.find(&format!("BtnTongMainPad_{idx}")) {
                screen.set_button_checked(id, idx == clamped_tab);
            }
        }
        let edits = [
            (
                LEGACY_GUILD_KICK_INPUT,
                active_tab == GuildMainTab::Overview,
            ),
            (
                LEGACY_GUILD_NOTICE_INPUT,
                active_tab == GuildMainTab::Overview,
            ),
            (LEGACY_GUILD_RULE_INPUT, active_tab == GuildMainTab::Manage),
        ];
        for (name, tab_visible) in edits {
            let Some(id) = screen.tree.find(name) else {
                continue;
            };
            if !in_guild {
                if screen.edits().focused() == Some(id) {
                    let _ = screen.blur_edit();
                }
                screen.clear_edit(id);
            } else if !tab_visible && screen.edits().focused() == Some(id) {
                let _ = screen.blur_edit();
            }
            if let Some(widget) = screen.tree.widget_mut(id) {
                widget
                    .flags
                    .set(WidgetFlags::HIDDEN, !in_guild || !tab_visible);
            }
        }
        for btn in [
            "Tab0/BtnTongKick",
            "Tab0/BtnUpdateMsg",
            "Tab0/BtnTongExit",
            "Tab2/BtnUpdateMsg",
        ] {
            if let Some(id) = screen.tree.find(btn) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::DISABLED, !in_guild);
                }
            }
        }
        return;
    }

    let edits_visible =
        in_guild && matches!(active_tab, GuildMainTab::Overview | GuildMainTab::Manage);
    for name in [GUILD_KICK_INPUT, GUILD_RULE_INPUT, GUILD_NOTICE_INPUT] {
        let Some(id) = screen.tree.find(name) else {
            continue;
        };
        if !in_guild {
            if screen.edits().focused() == Some(id) {
                let _ = screen.blur_edit();
            }
            screen.clear_edit(id);
        } else if !edits_visible && screen.edits().focused() == Some(id) {
            let _ = screen.blur_edit();
        }
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.flags.set(WidgetFlags::HIDDEN, !edits_visible);
        }
    }
}

/// Synchronizes `Tab1/BtnOnLine` checked state with `GuildUiState::online_only`.
pub(crate) fn sync_legacy_online_checkbox(shell: &mut DawnUiShell, online_only: bool) {
    let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
    else {
        return;
    };
    if let Some(id) = screen.tree.find("Tab1/BtnOnLine") {
        screen.set_button_checked(id, online_only);
    }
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
    Disabled(&'static str),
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
        GuildActionError::EmptyInput => "Input cannot be empty".to_owned(),
        GuildActionError::InputTooLong => "Input exceeds maximum guild text length".to_owned(),
        GuildActionError::RefreshCooldown { .. } => {
            "Không thể làm mới nhiều lần, xin đợi 1 phút!".to_owned()
        }
        GuildActionError::Unsupported(label) => format!("Unsupported action: {label}"),
    }
}

fn clipped_rect(root: RectI, panel_clip: RectI, x: i32, y: i32, w: i32, h: i32) -> (RectI, RectI) {
    let rect = RectI::new(root.x + x, root.y + y, w, h);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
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
    let is_disabled = matches!(btn.target, GuildButtonTarget::Disabled(_));
    let (fill, border, text_color) = if is_disabled {
        ([26, 30, 38, 200], [64, 70, 82, 220], [130, 138, 150])
    } else if btn.highlighted {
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
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (378, HEADER_Y_OFFSET, 90, 20),
                "Refresh",
                GuildButtonTarget::RefreshBase,
                false,
            );
            if !in_guild {
                push_button(
                    &mut buttons,
                    root,
                    panel_clip,
                    (198, BTN_ROW1_Y_OFFSET, 86, BTN_HEIGHT),
                    "Create",
                    GuildButtonTarget::Disabled("Create"),
                    false,
                );
            } else {
                push_button(
                    &mut buttons,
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
                    &mut buttons,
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
                    &mut buttons,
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
                    &mut buttons,
                    root,
                    panel_clip,
                    (12, BTN_ROW1_Y_OFFSET, 88, BTN_HEIGHT),
                    "Leave",
                    GuildButtonTarget::Leave,
                    false,
                );
                for (x, label) in [
                    (106, "Dismiss"),
                    (198, "Create"),
                    (290, "Appoint"),
                    (382, "Treasury"),
                ] {
                    push_button(
                        &mut buttons,
                        root,
                        panel_clip,
                        (x, BTN_ROW1_Y_OFFSET, 86, BTN_HEIGHT),
                        label,
                        GuildButtonTarget::Disabled(label),
                        false,
                    );
                }
                for (x, label) in [(12, "Totem"), (136, "MemberList"), (260, "EventHistory")] {
                    push_button(
                        &mut buttons,
                        root,
                        panel_clip,
                        (x, BTN_ROW2_Y_OFFSET, 118, BTN_HEIGHT),
                        label,
                        GuildButtonTarget::Disabled(label),
                        false,
                    );
                }
            }
        }
        GuildMainTab::Members => {
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (378, HEADER_Y_OFFSET, 90, 20),
                "Refresh",
                GuildButtonTarget::RefreshRoster,
                false,
            );
            if in_guild {
                push_button(
                    &mut buttons,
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
                        &mut buttons,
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
        GuildMainTab::Manage => {
            push_button(
                &mut buttons,
                root,
                panel_clip,
                (378, HEADER_Y_OFFSET, 90, 20),
                "Refresh",
                GuildButtonTarget::RefreshBase,
                false,
            );
            if in_guild {
                push_button(
                    &mut buttons,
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
                    &mut buttons,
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
                    &mut buttons,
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
                    &mut buttons,
                    root,
                    panel_clip,
                    (12, BTN_ROW1_Y_OFFSET, 88, BTN_HEIGHT),
                    "Leave",
                    GuildButtonTarget::Leave,
                    false,
                );
            }
        }
        GuildMainTab::Events => {
            if in_guild {
                push_button(
                    &mut buttons,
                    root,
                    panel_clip,
                    (12, EVENTS_TAB_TOOLBAR_Y_OFFSET, 148, 20),
                    "Làm mới nhật ký",
                    GuildButtonTarget::RefreshEvents,
                    false,
                );
                push_button(
                    &mut buttons,
                    root,
                    panel_clip,
                    (364, EVENTS_TAB_TOOLBAR_Y_OFFSET, 48, 20),
                    "Up",
                    GuildButtonTarget::EventScrollUp,
                    false,
                );
                push_button(
                    &mut buttons,
                    root,
                    panel_clip,
                    (418, EVENTS_TAB_TOOLBAR_Y_OFFSET, 50, 20),
                    "Down",
                    GuildButtonTarget::EventScrollDown,
                    false,
                );
            }
        }
    }
    buttons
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

fn format_opt<T: std::fmt::Display>(val: Option<T>) -> String {
    val.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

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
        .and_then(|id| {
            part.items.iter().position(|item| match item {
                DrawItem::Quad(q) => q.widget == id,
                DrawItem::Text(t) => t.widget == id,
            })
        })
        .unwrap_or(part.items.len());
    let added_quads = bg.stats.quads;
    part.items.splice(insert_at..insert_at, bg.items);
    part.stats.quads += added_quads;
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

fn draw_legacy_guild_overlay(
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

    let last_notice = match view {
        GuildPanelView::NotInGuild { last_notice } => {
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
            last_notice.as_ref()
        }
        GuildPanelView::MemberSummary {
            tong_name,
            tong_title,
            tong_name_id,
            tong_figure,
            tong_flag,
            level,
            population,
            rank,
            cash,
            personal_liveness,
            rule_text,
            notice_text,
            members,
            online_member_count,
            recent_events,
            last_notice,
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
                GuildMainTab::Overview => {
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
                        let (board_rect, board_clip) =
                            clipped_rect(root_rect, panel_clip, 16, y, 550, ROW_HEIGHT);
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
                GuildMainTab::Members => {
                    let (list_rect, rows) =
                        legacy_roster_rows(screen, root_rect, panel_clip, members, ui);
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
                GuildMainTab::Manage => {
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
                GuildMainTab::Events => {
                    for btn in legacy_tab3_buttons(root_rect, panel_clip, true) {
                        draw_button_box(part, screen.root, &btn);
                    }
                    let (box_rect, box_clip) =
                        clipped_rect(root_rect, panel_clip, 12, 86, 560, 286);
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
                        let (rect, scissor) =
                            clipped_rect(root_rect, panel_clip, 18, 92, 548, ROW_HEIGHT);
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
}

/// Draws the Guild panel backdrop, tabs, identity/telemetry fields, roster/boards/events, controls, and feedback.
pub(crate) fn draw_guild_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &GuildPanelView,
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
        draw_legacy_guild_overlay(screen, part, root.absolute, panel_clip, view, ui);
        return;
    }

    let show_edits = matches!(view, GuildPanelView::MemberSummary { .. })
        && matches!(ui.active_tab, GuildMainTab::Overview | GuildMainTab::Manage);
    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root.absolute,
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
            draw_edit_backdrop(&mut bg, screen, name, y, root.absolute, panel_clip);
        }
    } else {
        let edit_ids: [Option<WidgetId>; 3] = [
            screen.tree.find(GUILD_KICK_INPUT),
            screen.tree.find(GUILD_RULE_INPUT),
            screen.tree.find(GUILD_NOTICE_INPUT),
        ];
        part.items.retain(|item| {
            let widget = match item {
                DrawItem::Quad(q) => q.widget,
                DrawItem::Text(t) => t.widget,
            };
            !edit_ids.contains(&Some(widget))
        });
    }
    // DawnUiShell emits widget text and caret overlays before calling screen overlays, so prepend.
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let last_notice = match view {
        GuildPanelView::NotInGuild { last_notice } => {
            let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 12, 56, 456, 20);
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
            last_notice.as_ref()
        }
        GuildPanelView::MemberSummary {
            tong_name,
            tong_title,
            tong_name_id,
            tong_figure,
            tong_flag,
            level,
            population,
            rank,
            cash,
            personal_liveness,
            rule_text,
            notice_text,
            members,
            online_member_count,
            recent_events,
            last_notice,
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
                    let (title_rect, title_clip) = clipped_rect(
                        root.absolute,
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
                        root.absolute,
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
                            root.absolute,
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
                        let (rect, scissor) =
                            clipped_rect(root.absolute, panel_clip, 12, y, 456, COMPACT_ROW_HEIGHT);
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
                        root.absolute,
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
                            root.absolute,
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
                                root.absolute,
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
                        let (rect, scissor) =
                            clipped_rect(root.absolute, panel_clip, 12, y, 68, BTN_HEIGHT);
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
                GuildMainTab::Members => {
                    let count_str =
                        format_member_count(*online_member_count, *population, members.is_empty());
                    let summary = format!(
                        "Members: {count_str} | Lv:{} Cash:{} Live:{}",
                        format_opt(*level),
                        format_opt(*cash),
                        format_opt(*personal_liveness),
                    );
                    let (sum_rect, sum_clip) = clipped_rect(
                        root.absolute,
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
                    let rows = synthetic_roster_rows(root.absolute, panel_clip, members, ui);
                    if rows.is_empty() {
                        let (rect, scissor) = clipped_rect(
                            root.absolute,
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
                GuildMainTab::Manage => {
                    let (hdr_rect, hdr_clip) =
                        clipped_rect(root.absolute, panel_clip, 12, 54, 456, ROW_HEIGHT);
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
                        let (rect, scissor) =
                            clipped_rect(root.absolute, panel_clip, 12, y, 456, ROW_HEIGHT);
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
                        let (rect, scissor) =
                            clipped_rect(root.absolute, panel_clip, 12, y, 68, BTN_HEIGHT);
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
                GuildMainTab::Events => {
                    if recent_events.is_empty() {
                        let (rect, scissor) = clipped_rect(
                            root.absolute,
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
                                root.absolute,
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

fn handle_legacy_guild_click(
    screen: &OpenScreen,
    root_rect: RectI,
    panel_clip: RectI,
    view: &GuildPanelView,
    cursor: PointI,
    ui: &mut GuildUiState,
) -> Option<GuildClickOutcome> {
    if legacy_guild_widget_hits(screen, panel_clip, "Tab1/BtnRefresh", cursor, true) {
        let req = match view {
            GuildPanelView::MemberSummary { .. } => GuildActionRequest::QueryRosterAllRanks,
            GuildPanelView::NotInGuild { .. } => GuildActionRequest::RefreshBaseInfo,
        };
        return Some(GuildClickOutcome::Action(req));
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
    for (name, label) in LEGACY_UNSUPPORTED_GUILD_BUTTONS {
        if legacy_guild_widget_hits(screen, panel_clip, name, cursor, false) {
            return Some(GuildClickOutcome::Action(GuildActionRequest::Unsupported {
                label,
            }));
        }
    }
    None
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

    if let Some(btn) = guild_buttons(root.absolute, panel_clip, view, ui)
        .into_iter()
        .find(|b| b.scissor.contains(cursor))
    {
        return match btn.target {
            GuildButtonTarget::SelectTab(tab) => {
                ui.active_tab = tab;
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
            GuildButtonTarget::Disabled(label) => {
                Some(GuildClickOutcome::Action(GuildActionRequest::Unsupported {
                    label,
                }))
            }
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
