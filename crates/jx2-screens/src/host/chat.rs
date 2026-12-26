use std::collections::VecDeque;
use std::sync::Arc;

use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use jx2_app::NewsMarqueeView;
use jx2_social::{
    parse_chat_rich_spans, ChatChannelInfo, ChatChannelKind, ChatMessageSource, ChatPanelView,
    ChatRichSpan, ChatSendError, ChatTabFilter, DeliveredChatMessage, GM_CHANNEL_ID,
    TONG_CHANNEL_ID,
};
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    draw_item_tooltip_lines, parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen,
    PointI, RawValue, RectI, SpriteKey, TooltipLine, UiQuad, UiTextCmd, WidgetFlags, WidgetId,
    WndClass,
};

pub(crate) const CHAT_PANEL_HASH: u32 = 0x4A58_350C;
pub const LEGACY_CHAT_PANEL_HASH: u32 = 0x181b_ce67;
pub(crate) const LEGACY_PLAYER_BAR_HASH: u32 = 0x0c29_4e41;
pub(crate) const CHAT_INPUT_NAME: &str = "ChatInputEdit";
pub(crate) const LEGACY_CHAT_INPUT_NAME: &str = "InputEdit";

pub(crate) const SCRIPT_CHAT_SEND: &str = "ChatSend()";
pub(crate) const SCRIPT_CHAT_CYCLE_CHANNEL: &str = "ChatCycleChannel()";
pub(crate) const SCRIPT_CHAT_TOGGLE_GUILD: &str = "ChatToggleGuild()";
pub(crate) const SCRIPT_CHAT_TOGGLE_PARTY: &str = "ChatToggleParty()";
pub(crate) const SCRIPT_CHAT_SCROLL_UP: &str = "ChatScrollUp()";
pub(crate) const SCRIPT_CHAT_SCROLL_DOWN: &str = "ChatScrollDown()";
pub(crate) const SCRIPT_CHAT_SCROLL_BOTTOM: &str = "ChatScrollBottom()";
pub(crate) const SCRIPT_CHAT_TOGGLE_F3: &str = "ChatToggleF3()";
pub(crate) const SCRIPT_CHAT_TOGGLE_F4: &str = "ChatToggleF4()";
pub(crate) const SCRIPT_CHAT_TOGGLE_F5: &str = "ChatToggleF5()";
pub(crate) const SCRIPT_CHAT_TOGGLE_F11: &str = "ChatToggleF11()";
pub(crate) const SCRIPT_CHAT_OPEN_SYSTEM_MENU: &str = "ChatOpenSystemMenu()";
pub(crate) const SCRIPT_CHAT_TOGGLE_SIZE: &str = "ChatToggleSize()";
pub(crate) const SCRIPT_CHAT_SCROLL_THUMB: &str = "ChatScrollThumb()";
pub(crate) const SCRIPT_CHAT_TOGGLE_EMOTES: &str = "ChatToggleEmotes()";
pub(crate) const SCRIPT_CHAT_TOGGLE_MOTIONS: &str = "ChatToggleMotions()";
pub(crate) const SCRIPT_CHAT_TOGGLE_FIGHT_MODE: &str = "ChatToggleFightMode()";
pub(crate) const SCRIPT_CHAT_TOGGLE_MOTION_STATE: &str = "ChatToggleMotionState()";
pub(crate) const SCRIPT_CHAT_TOGGLE_FRIENDS: &str = "ChatToggleFriends()";
pub(crate) const SCRIPT_CHAT_TOGGLE_MERIDIAN: &str = "ChatToggleMeridian()";

pub(crate) const CHAT_FACE_EMOTES: [&str; 12] = [
    "/smile", "/laugh", "/cry", "/angry", "/shy", "/cool", "/sleep", "/love", "/wink", "/bye",
    "/clap", "/ok",
];
pub(crate) const CHAT_ACTION_MOTIONS: [&str; 6] =
    ["/bow", "/wave", "/sit", "/dance", "/cheer", "/salute"];

pub const NEWS_MARQUEE_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 6);
pub const ITEM_LINK_TOOLTIP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 7);

const LEGACY_TAB_BUTTON_SPR_HASH: u32 = 0xbd14_e7de;
const LEGACY_FILTER_TAB_START_X: i32 = 15;
const LEGACY_FILTER_TAB_START_Y: i32 = 120;
const LEGACY_FILTER_TAB_X_OFFSET: i32 = 55;
const LEGACY_FILTER_TAB_WIDTH: i32 = 52;
const LEGACY_FILTER_TAB_HEIGHT: i32 = 19;
const FILTER_TAB_Y_ABOVE: i32 = 20;
const FILTER_TAB_HEIGHT: i32 = 18;
const FILTER_TAB_GAP: i32 = 3;
const ITEM_LINK_COLOR: [u8; 3] = [255, 215, 64];
const NEWS_MARQUEE_WIDTH: i32 = 400;
const NEWS_MARQUEE_HEIGHT: i32 = 16;
const NEWS_MARQUEE_TOP: i32 = 38;
const NEWS_MARQUEE_COLOR: [u8; 3] = [166, 255, 202];
const NEWS_MARQUEE_SHADOW: [u8; 3] = [0, 0, 0];

pub(crate) const fn is_chat_panel_hash(hash: u32) -> bool {
    matches!(hash, CHAT_PANEL_HASH | LEGACY_CHAT_PANEL_HASH)
}

pub(crate) fn find_chat_input_id(screen: &OpenScreen) -> Option<WidgetId> {
    screen
        .tree
        .find(LEGACY_CHAT_INPUT_NAME)
        .or_else(|| screen.tree.find(CHAT_INPUT_NAME))
}
const RECALL_CAPACITY: usize = 8;
const MAX_VISIBLE_LINES: usize = 6;
const LINE_HEIGHT: i32 = 16;

const TAB_BAR_Y_OFFSET: i32 = 6;
const TAB_BAR_HEIGHT: i32 = 20;
const TAB_GAP: i32 = 4;
const GUILD_CHIP_WIDTH: i32 = 64;
const GUILD_CHIP_RIGHT_MARGIN: i32 = 8;
const LOG_Y_OFFSET: i32 = 30;
const BANNER_Y_OFFSET: i32 = 112;
const LEGACY_BANNER_Y_OFFSET: i32 = 100;
const CHIP_X_OFFSET: i32 = 8;
const CHIP_Y_OFFSET: i32 = 132;
const CHIP_WIDTH: i32 = 66;
const CHIP_HEIGHT: i32 = 20;
const INPUT_X_OFFSET: i32 = 78;
const INPUT_Y_OFFSET: i32 = 132;
const INPUT_WIDTH: i32 = 272;
const INPUT_HEIGHT: i32 = 20;

const CHAT_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=440\n\
Top=430\n\
Width=360\n\
Height=160\n\
\n\
[ChatInputEdit]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=78\n\
Top=132\n\
Width=272\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=255\n\
$Text=\n";

/// Builds the layout document for the persistent world chat panel.
pub(crate) fn chat_panel_layout() -> LayoutDoc {
    parse_layout(CHAT_PANEL_INI, CHAT_PANEL_HASH)
}

fn find_section_ci(doc: &LayoutDoc, name: &str) -> Option<usize> {
    doc.sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
}

/// Composes `0x181bce67` (`KUiMsgCentrePad`) and `0x0c294e41` (`KUiPlayerBar`) into one HUD root.
pub(crate) fn compose_legacy_chat_layout(
    chat_pad: &LayoutDoc,
    player_bar: &LayoutDoc,
) -> LayoutDoc {
    let mut doc = chat_pad.clone();
    doc.hash = LEGACY_CHAT_PANEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    let Some(main_idx) = find_section_ci(&doc, "Main").or(doc.root) else {
        return doc;
    };
    let main_top = doc.sections[main_idx].props().get_i32("Top").unwrap_or(354);
    let main_sec = &mut doc.sections[main_idx];
    main_sec.explicit.insert("Width", RawValue::text("800"));
    main_sec.explicit.insert("Height", RawValue::text("246"));
    main_sec.explicit.insert("Penetrable", RawValue::text("1"));

    let offset = doc.sections.len();
    let bar_root = find_section_ci(player_bar, "WndMain").or(player_bar.root);
    for (i, sec) in player_bar.sections.iter().enumerate() {
        let mut cloned = sec.clone();
        if Some(i) == bar_root {
            cloned.parent_index = Some(main_idx);
            cloned.implicit_parent = false;
            let bar_top = cloned.props().get_i32("Top").unwrap_or(530);
            cloned
                .explicit
                .insert("Top", RawValue::text((bar_top - main_top).to_string()));
            // Main carries the bottom anchor; a second AutoAglin on WndMain would shift the toolbar twice (evidence §1.3).
            for bag in std::iter::once(&mut cloned.explicit).chain(cloned.resolved.iter_mut()) {
                bag.insert("AutoAglin", RawValue::text("0"));
                bag.insert("XAglinType", RawValue::text("0"));
                bag.insert("YAglinType", RawValue::text("0"));
            }
        } else if cloned.name.starts_with("WndMain_") {
            // Skip resolution-specific duplicate root sections; WndMain holds the base 800x600 bar.
            cloned.parent_index = Some(main_idx);
            cloned.implicit_parent = false;
            cloned.explicit.insert("Width", RawValue::text("0"));
            cloned.explicit.insert("Height", RawValue::text("0"));
        } else {
            cloned.parent_index = bar_root.map(|r| offset + r).or(Some(main_idx));
            cloned.implicit_parent = false;
        }
        doc.sections.push(cloned);
    }
    doc.root = Some(main_idx);
    doc
}

/// Binds interactive chat/player-bar widgets and hides overlapping template variants on `0x181bce67`.
pub(crate) fn bind_legacy_chat_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_CHAT_PANEL_HASH {
        return;
    }
    if let Some(w) = screen.tree.widget_mut(screen.root) {
        w.flags.remove(WidgetFlags::DUMMY);
    }
    if let Some(id) = screen.tree.find("WndMain") {
        if let Some(w) = screen.tree.widget_mut(id) {
            if w.class == WndClass::WndWindow {
                w.class = WndClass::WndImage;
            }
            w.flags.remove(WidgetFlags::DUMMY);
            w.flags.insert(WidgetFlags::PENETRABLE);
        }
    }
    if let Some(id) = screen.tree.find("ChatRoom_List") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::PENETRABLE);
        }
    }
    if let Some(id) = screen.tree.find(LEGACY_CHAT_INPUT_NAME) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndEdit;
            w.flags.insert(WidgetFlags::INTERACTIVE);
            w.flags.remove(WidgetFlags::DUMMY);
            w.props.insert("Font", RawValue::text("12"));
            w.props.insert("Color", RawValue::text("255,255,255"));
            w.props.insert("MaxLen", RawValue::text("255"));
        }
        screen.clear_edit(id);
    }
    set_widget_button(screen, "BtnPinDao", Some(SCRIPT_CHAT_CYCLE_CHANNEL));
    set_widget_button(screen, "BtnSendMessage", Some(SCRIPT_CHAT_SEND));
    set_widget_button(screen, "BtnBangPai", Some(SCRIPT_CHAT_TOGGLE_GUILD));
    set_widget_button(screen, "BtnZuDui", Some(SCRIPT_CHAT_TOGGLE_PARTY));
    set_widget_button(screen, "ChatRoom_Up", Some(SCRIPT_CHAT_SCROLL_UP));
    set_widget_button(screen, "ChatRoom_Down", Some(SCRIPT_CHAT_SCROLL_DOWN));
    set_widget_button(screen, "ChatRoom_Bottom", Some(SCRIPT_CHAT_SCROLL_BOTTOM));
    set_widget_button(screen, "BtnRoleInfo", Some(SCRIPT_CHAT_TOGGLE_F3));
    set_widget_button(screen, "BtnDaoJu", Some(SCRIPT_CHAT_TOGGLE_F4));
    set_widget_button(screen, "BtnSkill", Some(SCRIPT_CHAT_TOGGLE_F5));
    set_widget_button(screen, "BtnRenWu", Some(SCRIPT_CHAT_TOGGLE_F11));
    set_widget_button(screen, "BtnXiTong", Some(SCRIPT_CHAT_OPEN_SYSTEM_MENU));
    for (btn, script) in [
        ("SizeBtn", SCRIPT_CHAT_TOGGLE_SIZE),
        ("ChatRoom_Scroll_Btn", SCRIPT_CHAT_SCROLL_THUMB),
        ("BtnBiaoQing", SCRIPT_CHAT_TOGGLE_EMOTES),
        ("BtnZhiTiDongZhuo", SCRIPT_CHAT_TOGGLE_MOTIONS),
        ("BtnFightMode_Normal", SCRIPT_CHAT_TOGGLE_FIGHT_MODE),
        ("BtnMotionState_Run", SCRIPT_CHAT_TOGGLE_MOTION_STATE),
        ("BtnHaoYou", SCRIPT_CHAT_TOGGLE_FRIENDS),
        ("BtnMeridian", SCRIPT_CHAT_TOGGLE_MERIDIAN),
    ] {
        set_widget_button(screen, btn, Some(script));
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DISABLED);
            }
        }
    }
    for hidden in [
        "TabButton",
        "BtnBattleGround",
        "BtnFightMode_Compare_1",
        "BtnFightMode_Compare_2",
        "BtnFightMode_Compare_3",
        "BtnFightMode_Death",
        "BtnFightMode_Tong",
        "BtnListFightMode",
        "BtnListFightMode_List",
        "BtnListCombatState",
        "BtnListCombatState_List",
        "BtnListCombatState_Battle",
        "BtnListCombatState_GestConvention",
        "BtnList3V3Info",
        "BtnListCombatState_pvp",
        "BtnListMotionState",
        "BtnListMotionState_List",
        "BtnMotionState_Walk",
        "BtnMotionState_Sit",
        "WndMain_01",
        "WndMain_02",
        "WndMain_03",
    ] {
        hide_widget(screen, hidden);
    }
    strip_missing_sprites(screen, sprite_exists);
}

/// UI-local state for the chat panel (active channel, filter tab, scrollback, recall ring, error banner, item-link tooltip).
#[derive(Debug, Default)]
pub(crate) struct ChatUiState {
    pub active_channel_id: Option<u32>,
    pub active_tab: ChatTabFilter,
    pub scroll_offset: usize,
    pub recall: VecDeque<String>,
    pub recall_cursor: Option<usize>,
    pub status_banner: Option<String>,
    pub active_item_link_tooltip: Option<(PointI, Vec<TooltipLine>)>,
    pub(crate) cycle_whisper_index: Option<usize>,
    pub(crate) last_cycled_whisper_prefix: Option<String>,
    // TODO(FEAT-23-STAGE2): hook SizeBtn/KUiFaceSelector/BtnHaoYou/BtnMeridian into host.rs & game_session.rs.
    pub expanded_log: bool,
    pub face_selector_open: bool,
    pub action_menu_open: bool,
    #[allow(dead_code)]
    pub fight_mode_menu_open: bool,
    #[allow(dead_code)]
    pub motion_run: bool,
    #[allow(dead_code)]
    pub fight_mode_pk: bool,
    pub selected_emote: Option<String>,
    pub script_chat_font_size: Option<i32>,
    pub script_channel_colors: std::collections::BTreeMap<String, [u8; 3]>,
}

pub(crate) fn parse_script_rgb(spec: &str) -> Option<[u8; 3]> {
    let mut parts = spec.split(',').map(str::trim);
    let r = parts.next()?.parse::<u8>().ok()?;
    let g = parts.next()?.parse::<u8>().ok()?;
    let b = parts.next()?.parse::<u8>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some([r, g, b])
}

fn chat_row_height(ui: &ChatUiState) -> i32 {
    LINE_HEIGHT.max(ui.script_chat_font_size.unwrap_or(12) + 4)
}

/// Outcome produced by [`handle_chat_script_action`] or [`handle_chat_overlay_click`].
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): consumed by host.rs script/click dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ChatButtonAction {
    OpenTarget(&'static str),
    InsertText(String),
    ToggleMotionRun(bool),
    ToggleFightMode(bool),
    Consumed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ChatCycleTarget {
    Channel(u32),
    Whisper(String),
}

impl ChatUiState {
    /// Appends a successfully queued raw message to the 8-slot recall ring and resets the cursor.
    pub(crate) fn push_recall(&mut self, text: String) {
        self.recall_cursor = None;
        if self.recall.len() >= RECALL_CAPACITY {
            self.recall.pop_front();
        }
        self.recall.push_back(text);
    }

    /// Steps through the input recall ring (`delta < 0` for older, `delta > 0` for newer).
    pub(crate) fn step_recall(&mut self, delta: isize) -> Option<&str> {
        if self.recall.is_empty() || delta == 0 {
            return None;
        }
        match self.recall_cursor {
            None => {
                if delta < 0 {
                    let idx = self.recall.len() - 1;
                    self.recall_cursor = Some(idx);
                    self.recall.get(idx).map(String::as_str)
                } else {
                    None
                }
            }
            Some(cur) => {
                if delta < 0 {
                    let next = cur.saturating_sub(delta.unsigned_abs());
                    self.recall_cursor = Some(next);
                    self.recall.get(next).map(String::as_str)
                } else {
                    let next = cur.saturating_add(delta as usize);
                    if next >= self.recall.len() {
                        self.recall_cursor = None;
                        Some("")
                    } else {
                        self.recall_cursor = Some(next);
                        self.recall.get(next).map(String::as_str)
                    }
                }
            }
        }
    }

    /// Resolves the active channel against the authoritative subscribed channel list.
    pub(crate) fn resolved_channel<'a>(
        &self,
        view: &'a ChatPanelView,
    ) -> Option<&'a ChatChannelInfo> {
        self.active_channel_id
            .and_then(|id| view.channels.iter().find(|ch| ch.channel_id == id))
            .or_else(|| view.channels.first())
    }

    /// Cycles across `[0 .. channels + recent_whispers)` by `delta` (`KUiPlayerBar::SwitchChannel`).
    pub(crate) fn cycle_channel(
        &mut self,
        view: &ChatPanelView,
        delta: isize,
    ) -> Option<ChatCycleTarget> {
        let total = view.channels.len() + view.recent_whispers.len();
        if total == 0 {
            self.active_channel_id = None;
            self.cycle_whisper_index = None;
            self.last_cycled_whisper_prefix = None;
            return None;
        }
        let next_idx = if view.channels.is_empty() {
            match self.cycle_whisper_index {
                Some(w) if w < view.recent_whispers.len() => {
                    (w as isize + delta).rem_euclid(total as isize) as usize
                }
                _ => {
                    if delta >= 0 {
                        0
                    } else {
                        total - 1
                    }
                }
            }
        } else {
            let current_idx = match self.cycle_whisper_index {
                Some(w) if w < view.recent_whispers.len() => view.channels.len() + w,
                _ => self
                    .resolved_channel(view)
                    .and_then(|active| {
                        view.channels
                            .iter()
                            .position(|ch| ch.channel_id == active.channel_id)
                    })
                    .unwrap_or(0),
            };
            (current_idx as isize + delta).rem_euclid(total as isize) as usize
        };
        if next_idx < view.channels.len() {
            let next_id = view.channels[next_idx].channel_id;
            let changed =
                self.cycle_whisper_index.is_some() || self.active_channel_id != Some(next_id);
            self.cycle_whisper_index = None;
            self.active_channel_id = Some(next_id);
            changed.then_some(ChatCycleTarget::Channel(next_id))
        } else {
            let widx = next_idx - view.channels.len();
            let changed = self.cycle_whisper_index != Some(widx);
            self.cycle_whisper_index = Some(widx);
            changed.then(|| ChatCycleTarget::Whisper(view.recent_whispers[widx].clone()))
        }
    }

    /// Formats a local send failure into a short transient banner string.
    pub(crate) fn format_error(err: ChatSendError) -> String {
        match err {
            ChatSendError::Disconnected => "SEND FAILED: NOT CONNECTED".to_string(),
            ChatSendError::EmptyMessage => "SEND FAILED: EMPTY MESSAGE".to_string(),
            ChatSendError::ChannelNotSubscribed => "SEND FAILED: NO SUBSCRIBED CHANNEL".to_string(),
            ChatSendError::MessageTooLong { max_bytes } => {
                format!("SEND FAILED: MESSAGE TOO LONG (MAX {max_bytes}B)")
            }
            ChatSendError::RateLimited { retry_after_ms } => format!(
                "Không thể gửi tin liên tục, hãy đợi {} giây thử lại",
                retry_after_ms.div_ceil(1_000).max(1)
            ),
            ChatSendError::SelfWhisper => "SEND FAILED: CANNOT WHISPER SELF".to_string(),
            ChatSendError::InvalidTarget => "SEND FAILED: INVALID TARGET".to_string(),
            ChatSendError::GmPrefixRequired => "SEND FAILED: GM REQUIRES ? OR [GM]".to_string(),
            ChatSendError::GmPrefixForbidden => "SEND FAILED: ?GM ONLY ON GM CHANNEL".to_string(),
            ChatSendError::ChannelReadOnly => "SEND FAILED: CHANNEL IS READ-ONLY".to_string(),
            ChatSendError::FilteredText => {
                "SEND FAILED: MESSAGE CONTAINS FILTERED WORDS".to_string()
            }
            ChatSendError::ChannelBanned => "SEND FAILED: CHANNEL IS MUTED/BANNED".to_string(),
            ChatSendError::InsufficientLevel { required } => {
                format!("SEND FAILED: REQUIRES LEVEL {required}")
            }
            ChatSendError::InsufficientMoney { required } => {
                format!("SEND FAILED: REQUIRES {required} COPPER")
            }
            ChatSendError::InsufficientMana { required_percent } => {
                format!("SEND FAILED: REQUIRES {required_percent}% MANA")
            }
            ChatSendError::InsufficientStamina { required_percent } => {
                format!("SEND FAILED: REQUIRES {required_percent}% STAMINA")
            }
        }
    }
}

/// Dispatches script tokens from the 8 PlayerBar / Chat toolbar buttons.
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): hook into host.rs script dispatch.
pub(crate) fn handle_chat_script_action(
    token: &str,
    ui: &mut ChatUiState,
    view: &ChatPanelView,
) -> Option<ChatButtonAction> {
    match token {
        SCRIPT_CHAT_TOGGLE_SIZE => {
            ui.expanded_log = !ui.expanded_log;
            Some(ChatButtonAction::Consumed)
        }
        SCRIPT_CHAT_SCROLL_THUMB => {
            let limit = visible_line_limit_expanded(ui.status_banner.is_some(), ui.expanded_log);
            let total = filtered_message_count(view, ui.active_tab);
            let max_scroll = total.saturating_sub(limit);
            ui.scroll_offset = if ui.scroll_offset >= max_scroll {
                0
            } else {
                (ui.scroll_offset + 1).min(max_scroll)
            };
            Some(ChatButtonAction::Consumed)
        }
        SCRIPT_CHAT_TOGGLE_EMOTES => {
            ui.face_selector_open = !ui.face_selector_open;
            if ui.face_selector_open {
                ui.action_menu_open = false;
                ui.fight_mode_menu_open = false;
            }
            Some(ChatButtonAction::Consumed)
        }
        SCRIPT_CHAT_TOGGLE_MOTIONS => {
            ui.action_menu_open = !ui.action_menu_open;
            if ui.action_menu_open {
                ui.face_selector_open = false;
                ui.fight_mode_menu_open = false;
            }
            Some(ChatButtonAction::Consumed)
        }
        SCRIPT_CHAT_TOGGLE_FIGHT_MODE => {
            ui.fight_mode_pk = !ui.fight_mode_pk;
            ui.fight_mode_menu_open = false;
            Some(ChatButtonAction::ToggleFightMode(ui.fight_mode_pk))
        }
        SCRIPT_CHAT_TOGGLE_MOTION_STATE => {
            ui.motion_run = !ui.motion_run;
            Some(ChatButtonAction::ToggleMotionRun(ui.motion_run))
        }
        SCRIPT_CHAT_TOGGLE_FRIENDS => Some(ChatButtonAction::OpenTarget("friend")),
        SCRIPT_CHAT_TOGGLE_MERIDIAN => Some(ChatButtonAction::OpenTarget("meridian")),
        _ => None,
    }
}

struct ChannelTabRect<'a> {
    channel: &'a ChatChannelInfo,
    label: &'a str,
    rect: RectI,
    scissor: RectI,
}

fn chat_tab_bar_bounds(is_legacy: bool, root: RectI) -> (i32, i32, i32, i32) {
    if is_legacy {
        (root.x + 14, root.y + 150, root.x + 245, 19)
    } else {
        (
            root.x + 8,
            root.y + TAB_BAR_Y_OFFSET,
            root.x + root.width - GUILD_CHIP_RIGHT_MARGIN - GUILD_CHIP_WIDTH - TAB_GAP,
            TAB_BAR_HEIGHT,
        )
    }
}

fn channel_tab_rects<'a>(
    is_legacy: bool,
    root: RectI,
    viewport: (i32, i32),
    view: &'a ChatPanelView,
    metrics: &dyn TextMetrics,
) -> Vec<ChannelTabRect<'a>> {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let (mut x, y, max_right, tab_h) = chat_tab_bar_bounds(is_legacy, root);
    let mut tabs = Vec::with_capacity(view.channels.len());
    let width_for = |label: &str| (metrics.advance(label, 12) + 8).clamp(38, 76);
    let full_width = view
        .channels
        .iter()
        .map(|channel| width_for(&channel.name) + TAB_GAP)
        .sum::<i32>()
        - TAB_GAP;
    let compact = view.channels.len() > 4 && x + full_width > max_right;

    for channel in &view.channels {
        let label = if compact {
            let end = channel
                .name
                .char_indices()
                .nth(2)
                .map_or(channel.name.len(), |(i, _)| i);
            &channel.name[..end]
        } else {
            &channel.name
        };
        let width = width_for(label);
        if x + width > max_right {
            break;
        }
        let rect = RectI::new(x, y, width, tab_h);
        let scissor = rect.intersect(&root).intersect(&viewport_rect);
        if !scissor.is_empty() {
            tabs.push(ChannelTabRect {
                channel,
                label,
                rect,
                scissor,
            });
        }
        x += width + TAB_GAP;
    }
    tabs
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ChatLogHit {
    ItemLink {
        genre: u16,
        detail: u16,
        particular: u16,
    },
    Sender(String),
}

struct FilterTabRect {
    tab: ChatTabFilter,
    label: &'static str,
    rect: RectI,
    scissor: RectI,
}

fn filter_tab_rects(
    is_legacy: bool,
    root: RectI,
    viewport: (i32, i32),
    metrics: &dyn TextMetrics,
) -> Vec<FilterTabRect> {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let mut tabs = Vec::with_capacity(ChatTabFilter::ALL.len());
    if is_legacy {
        // See docs/evidence/f3-attribute-pad-and-hud-zorder.md §5 ([TabButtons] StartX=15, StartY=120, XOffset=55).
        for (idx, tab) in ChatTabFilter::ALL.into_iter().enumerate() {
            let rect = RectI::new(
                root.x + LEGACY_FILTER_TAB_START_X + (idx as i32) * LEGACY_FILTER_TAB_X_OFFSET,
                root.y + LEGACY_FILTER_TAB_START_Y,
                LEGACY_FILTER_TAB_WIDTH,
                LEGACY_FILTER_TAB_HEIGHT,
            );
            let scissor = rect.intersect(&root).intersect(&viewport_rect);
            if !scissor.is_empty() {
                tabs.push(FilterTabRect {
                    tab,
                    label: tab.label(),
                    rect,
                    scissor,
                });
            }
        }
        return tabs;
    }
    let mut x = root.x + 4;
    let y = root.y - FILTER_TAB_Y_ABOVE;
    for tab in ChatTabFilter::ALL {
        let label = tab.label();
        let width = (metrics.advance(label, 12) + 8).clamp(34, 84);
        let rect = RectI::new(x, y, width, FILTER_TAB_HEIGHT);
        let scissor = rect.intersect(&viewport_rect);
        if !scissor.is_empty() {
            tabs.push(FilterTabRect {
                tab,
                label,
                rect,
                scissor,
            });
        }
        x += width + FILTER_TAB_GAP;
    }
    tabs
}

fn chat_log_bounds(is_legacy: bool, root: RectI) -> (i32, i32, i32) {
    if is_legacy {
        (root.x + 24, root.y + 4, 272)
    } else {
        (root.x + 8, root.y + LOG_Y_OFFSET, root.width - 16)
    }
}

pub(crate) fn filtered_message_count(view: &ChatPanelView, active_tab: ChatTabFilter) -> usize {
    view.messages
        .iter()
        .filter(|msg| active_tab.matches(msg, &view.channels))
        .count()
}

fn visible_filtered_messages<'a>(
    view: &'a ChatPanelView,
    active_tab: ChatTabFilter,
    scroll_offset: usize,
    has_banner: bool,
    expanded: bool,
) -> Vec<&'a DeliveredChatMessage> {
    let filtered: Vec<&'a DeliveredChatMessage> = view
        .messages
        .iter()
        .filter(|msg| active_tab.matches(msg, &view.channels))
        .collect();
    let visible_limit = visible_line_limit_expanded(has_banner, expanded);
    let total = filtered.len();
    let max_scroll = total.saturating_sub(visible_limit);
    let clamped_scroll = scroll_offset.min(max_scroll);
    let end = total.saturating_sub(clamped_scroll);
    let start = end.saturating_sub(visible_limit);
    filtered[start..end].to_vec()
}

fn message_sender(msg: &DeliveredChatMessage) -> Option<&str> {
    match &msg.source {
        ChatMessageSource::Channel { sender, .. } if !sender.is_empty() => Some(sender.as_str()),
        ChatMessageSource::Whisper { source, .. } if !source.is_empty() => Some(source.as_str()),
        _ => None,
    }
}

fn format_message_prefix_and_color(
    view: &ChatPanelView,
    ui: &ChatUiState,
    msg: &DeliveredChatMessage,
) -> (String, [u8; 3]) {
    match &msg.source {
        ChatMessageSource::System => ("[SYSTEM] ".to_string(), [255, 224, 128]),
        ChatMessageSource::Whisper {
            source,
            sender,
            status,
        } => {
            let color = if *status == 2 {
                [220, 120, 120]
            } else if sender.is_empty() || sender != source {
                [255, 226, 168]
            } else {
                [252, 151, 255]
            };
            let prefix = if sender.is_empty() {
                format!("[TO {source}] ")
            } else {
                format!("[WHISPER {source}] {sender}: ")
            };
            (prefix, color)
        }
        ChatMessageSource::Channel {
            channel_id,
            sender,
            succeeded,
        } => {
            let channel = view.channels.iter().find(|c| c.channel_id == *channel_id);
            let channel_name = channel
                .map(|c| c.name.as_str())
                .unwrap_or(match *channel_id {
                    TONG_CHANNEL_ID => "Bang hội",
                    GM_CHANNEL_ID => "GM",
                    _ => "CH",
                });
            let color = if !*succeeded {
                [220, 120, 120]
            } else if let Some(rgb) = ui
                .script_channel_colors
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(channel_name))
                .map(|(_, rgb)| *rgb)
            {
                rgb
            } else {
                let kind = channel.map(|c| c.kind).unwrap_or(match *channel_id {
                    TONG_CHANNEL_ID => ChatChannelKind::Tong,
                    GM_CHANNEL_ID => ChatChannelKind::Gm,
                    _ => ChatChannelKind::Other,
                });
                kind.rgb_color()
            };
            let prefix = if sender.is_empty() {
                format!("[{channel_name}] ")
            } else {
                format!("[{channel_name}] {sender}: ")
            };
            (prefix, color)
        }
    }
}

struct MessageSegment {
    text: String,
    color: [u8; 3],
    rect: RectI,
    link: Option<(u16, u16, u16)>,
}

fn layout_message_segments(
    view: &ChatPanelView,
    ui: &ChatUiState,
    msg: &DeliveredChatMessage,
    row_rect: RectI,
    metrics: &dyn TextMetrics,
) -> (bool, Vec<MessageSegment>) {
    let (prefix, base_color) = format_message_prefix_and_color(view, ui, msg);
    let spans = parse_chat_rich_spans(&msg.text);
    let has_item_link = spans
        .iter()
        .any(|span| matches!(span, ChatRichSpan::ItemLink { .. }));

    if !has_item_link {
        let full = format!("{prefix}{}", msg.text);
        return (
            false,
            vec![MessageSegment {
                text: full,
                color: base_color,
                rect: row_rect,
                link: None,
            }],
        );
    }

    struct RawSegment {
        text: String,
        color: [u8; 3],
        link: Option<(u16, u16, u16)>,
    }

    let mut raw_segments: Vec<RawSegment> = Vec::with_capacity(spans.len() + 1);
    raw_segments.push(RawSegment {
        text: prefix,
        color: base_color,
        link: None,
    });
    for span in spans {
        match span {
            ChatRichSpan::Text(t) => raw_segments.push(RawSegment {
                text: t,
                color: base_color,
                link: None,
            }),
            ChatRichSpan::ItemLink {
                genre,
                detail,
                particular,
                label,
            } => {
                let display = if label.starts_with('[') && label.ends_with(']') {
                    label
                } else {
                    format!("[{label}]")
                };
                raw_segments.push(RawSegment {
                    text: display,
                    color: ITEM_LINK_COLOR,
                    link: Some((genre, detail, particular)),
                });
            }
        }
    }

    let row_right = row_rect.x + row_rect.width;
    let mut x = row_rect.x;
    let mut out = Vec::with_capacity(raw_segments.len());
    for RawSegment { text, color, link } in raw_segments {
        if text.is_empty() {
            continue;
        }
        let remaining = row_right - x;
        if remaining <= 0 {
            break;
        }
        let advance = metrics.advance(&text, 12).max(1);
        let seg_rect = RectI::new(x, row_rect.y, advance.min(remaining), row_rect.height);
        out.push(MessageSegment {
            text,
            color,
            rect: seg_rect,
            link,
        });
        x += advance;
    }
    (true, out)
}

/// Draws the chat panel backdrop, input frame, channel tabs, delivered log, selector chip, and error banner.
pub(crate) fn draw_chat_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &ChatPanelView,
    ui: &ChatUiState,
    metrics: &dyn TextMetrics,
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

    let is_legacy = screen.hash == LEGACY_CHAT_PANEL_HASH;
    let edit_id = find_chat_input_id(screen);
    let input_rect = edit_id
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
        .unwrap_or_else(|| {
            RectI::new(
                root.absolute.x + INPUT_X_OFFSET,
                root.absolute.y + INPUT_Y_OFFSET,
                INPUT_WIDTH,
                INPUT_HEIGHT,
            )
        });
    let input_clip = input_rect.intersect(&panel_clip);

    // Prepend backgrounds so DawnUiShell's edit text and caret/preedit draw on top.
    let mut bg = DrawList::default();
    if is_legacy {
        let log_bg = screen
            .tree
            .find("ChatRoom_List")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute)
            .unwrap_or_else(|| RectI::new(root.absolute.x + 20, root.absolute.y, 280, 120));
        let log_clip = log_bg.intersect(&panel_clip);
        if !log_clip.is_empty() {
            append_solid_box(
                &mut bg,
                screen.root,
                log_bg,
                [10, 14, 20, 145],
                [64, 76, 96, 180],
                log_clip,
            );
        }
    } else {
        append_solid_box(
            &mut bg,
            screen.root,
            root.absolute,
            [16, 20, 28, 210],
            [100, 114, 136, 255],
            panel_clip,
        );
        if !input_clip.is_empty() {
            let focused = edit_id.is_some() && screen.edits().focused() == edit_id;
            let (fill, border) = if focused {
                ([20, 26, 36, 235], [140, 180, 240, 255])
            } else {
                ([14, 18, 26, 210], [88, 100, 120, 255])
            };
            append_solid_box(
                &mut bg,
                edit_id.unwrap_or(screen.root),
                input_rect,
                fill,
                border,
                input_clip,
            );
        }
    }
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    for ftab in filter_tab_rects(is_legacy, root.absolute, viewport, metrics) {
        let is_active = ui.active_tab == ftab.tab;
        let text_color = if is_active {
            [255, 255, 255]
        } else {
            [200, 208, 220]
        };
        if is_legacy {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: screen.root,
                key: SpriteKey::new(LEGACY_TAB_BUTTON_SPR_HASH, u16::from(is_active)),
                dst: ftab.rect,
                src: None,
                stretch: false,
                tint: [255, 255, 255, 255],
                scissor: ftab.scissor,
            }));
            part.stats.quads += 1;
        } else {
            let (fill, border) = if is_active {
                ([56, 72, 98, 235], [140, 168, 210, 255])
            } else {
                ([24, 30, 42, 220], [82, 92, 112, 255])
            };
            append_solid_box(part, screen.root, ftab.rect, fill, border, ftab.scissor);
        }
        push_text(
            part,
            screen.root,
            Arc::from(ftab.label),
            text_color,
            ftab.rect,
            ftab.scissor,
        );
    }

    let active_id = ui.resolved_channel(view).map(|c| c.channel_id);
    for tab in channel_tab_rects(is_legacy, root.absolute, viewport, view, metrics) {
        let is_active = active_id == Some(tab.channel.channel_id);
        let text_color = if is_active {
            [255, 255, 255]
        } else {
            [200, 208, 220]
        };
        if is_legacy {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: screen.root,
                key: SpriteKey::new(LEGACY_TAB_BUTTON_SPR_HASH, u16::from(is_active)),
                dst: tab.rect,
                src: None,
                stretch: false,
                tint: [255, 255, 255, 255],
                scissor: tab.scissor,
            }));
            part.stats.quads += 1;
        } else {
            let (fill, border) = if is_active {
                ([56, 72, 98, 235], [140, 168, 210, 255])
            } else {
                ([28, 34, 46, 220], [82, 92, 112, 255])
            };
            append_solid_box(part, screen.root, tab.rect, fill, border, tab.scissor);
        }
        push_text(
            part,
            screen.root,
            Arc::from(tab.label),
            text_color,
            tab.rect,
            tab.scissor,
        );
    }

    let visible_messages = visible_filtered_messages(
        view,
        ui.active_tab,
        ui.scroll_offset,
        ui.status_banner.is_some(),
        ui.expanded_log,
    );
    let (log_x, log_y, log_w) = chat_log_bounds(is_legacy, root.absolute);
    let row_height = chat_row_height(ui);
    for (row_idx, msg) in visible_messages.iter().enumerate() {
        let row_rect = RectI::new(
            log_x,
            log_y + (row_idx as i32) * row_height,
            log_w,
            row_height,
        );
        let row_clip = row_rect.intersect(&panel_clip);
        if row_clip.is_empty() {
            continue;
        }
        let (_, segments) = layout_message_segments(view, ui, msg, row_rect, metrics);
        for seg in segments {
            let scissor = seg.rect.intersect(&row_clip);
            if scissor.is_empty() {
                continue;
            }
            push_text(
                part,
                screen.root,
                Arc::from(seg.text.as_str()),
                seg.color,
                seg.rect,
                scissor,
            );
        }
    }

    if let Some(banner) = ui.status_banner.as_deref() {
        let banner_rect = if is_legacy {
            RectI::new(
                root.absolute.x + 20,
                root.absolute.y + LEGACY_BANNER_Y_OFFSET,
                280,
                LINE_HEIGHT,
            )
        } else {
            RectI::new(
                root.absolute.x + 8,
                root.absolute.y + BANNER_Y_OFFSET,
                root.absolute.width - 16,
                LINE_HEIGHT,
            )
        };
        let banner_clip = banner_rect.intersect(&panel_clip);
        if !banner_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                banner_rect,
                [44, 22, 26, 235],
                [160, 72, 72, 255],
                banner_clip,
            );
            push_text(
                part,
                screen.root,
                Arc::from(banner),
                [255, 140, 120],
                banner_rect,
                banner_clip,
            );
        }
    }

    if !is_legacy {
        let chip_rect = RectI::new(
            root.absolute.x + CHIP_X_OFFSET,
            root.absolute.y + CHIP_Y_OFFSET,
            CHIP_WIDTH,
            CHIP_HEIGHT,
        );
        let chip_clip = chip_rect.intersect(&panel_clip);
        if !chip_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                chip_rect,
                [32, 42, 58, 230],
                [100, 114, 136, 255],
                chip_clip,
            );
            let chip_label = ui
                .resolved_channel(view)
                .map(|c| c.name.as_str())
                .unwrap_or("NONE");
            push_text(
                part,
                screen.root,
                Arc::from(chip_label),
                [240, 240, 240],
                chip_rect,
                chip_clip,
            );
        }
    } else if let Some(pin_id) = screen.tree.find("BtnPinDao") {
        if let Some(pin_rect) = screen.tree.widget(pin_id).map(|w| w.absolute) {
            let pin_clip = pin_rect.intersect(&panel_clip);
            if !pin_clip.is_empty() {
                let short_label: String = ui
                    .resolved_channel(view)
                    .and_then(|c| c.name.chars().next())
                    .map(|ch| ch.to_uppercase().to_string())
                    .unwrap_or_else(|| "?".to_string());
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: pin_id,
                    text: Arc::from(short_label.as_str()),
                    font: 12,
                    color: [255, 232, 160],
                    border: None,
                    rect: pin_rect,
                    h_align: 1,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: pin_clip,
                }));
                part.stats.texts += 1;
            }
        }
    }

    if let Some((guild_rect, guild_clip)) =
        guild_toggle_chip_rect(is_legacy, root.absolute, viewport)
    {
        let guild_clip = guild_clip.intersect(&panel_clip);
        if !guild_clip.is_empty() {
            append_solid_box(
                part,
                screen.root,
                guild_rect,
                [36, 48, 66, 230],
                [110, 128, 154, 255],
                guild_clip,
            );
            push_text(
                part,
                screen.root,
                Arc::from("[GUILD]"),
                [240, 240, 240],
                guild_rect,
                guild_clip,
            );
        }
    }

    draw_chat_picker_overlay(screen, part, root.absolute, panel_clip, ui);
}

fn chat_picker_items(ui: &ChatUiState) -> Option<(&'static str, &'static [&'static str])> {
    if ui.face_selector_open {
        Some(("KUiFaceSelector", &CHAT_FACE_EMOTES))
    } else if ui.action_menu_open {
        Some(("Motions", &CHAT_ACTION_MOTIONS))
    } else {
        None
    }
}

struct ChatPickerLayout {
    box_rect: RectI,
    box_clip: RectI,
    cells: Vec<(usize, RectI, RectI)>,
}

fn chat_picker_cell_rects(
    root: RectI,
    panel_clip: RectI,
    count: usize,
) -> Option<ChatPickerLayout> {
    if count == 0 {
        return None;
    }
    let cols = 4usize;
    let rows = count.div_ceil(cols);
    let cell_w = 56;
    let cell_h = 20;
    let pad = 6;
    let w = (cols as i32) * cell_w + pad * 2;
    let h = 20 + (rows as i32) * cell_h + pad * 2;
    let x = root.x + 18;
    let y = (root.y + 8)
        .min(root.y + root.height - h - 24)
        .max(root.y + 4);
    let box_rect = RectI::new(x, y, w, h);
    let box_clip = box_rect.intersect(&panel_clip);
    if box_clip.is_empty() {
        return None;
    }
    let mut cells = Vec::with_capacity(count);
    for idx in 0..count {
        let col = (idx % cols) as i32;
        let row = (idx / cols) as i32;
        let rect = RectI::new(
            box_rect.x + pad + col * cell_w,
            box_rect.y + 20 + pad + row * cell_h,
            cell_w - 4,
            cell_h - 2,
        );
        let scissor = rect.intersect(&box_clip);
        if !scissor.is_empty() {
            cells.push((idx, rect, scissor));
        }
    }
    Some(ChatPickerLayout {
        box_rect,
        box_clip,
        cells,
    })
}

fn draw_chat_picker_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    root: RectI,
    panel_clip: RectI,
    ui: &ChatUiState,
) {
    let Some((title, items)) = chat_picker_items(ui) else {
        return;
    };
    let Some(layout) = chat_picker_cell_rects(root, panel_clip, items.len()) else {
        return;
    };
    let (box_rect, box_clip, cells) = (layout.box_rect, layout.box_clip, layout.cells);
    append_solid_box(
        part,
        screen.root,
        box_rect,
        [20, 26, 38, 240],
        [180, 160, 88, 255],
        box_clip,
    );
    let title_rect = RectI::new(box_rect.x + 6, box_rect.y + 2, box_rect.width - 12, 16);
    let title_clip = title_rect.intersect(&box_clip);
    if !title_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from(title),
            [255, 224, 128],
            title_rect,
            title_clip,
        );
    }
    for (idx, rect, scissor) in cells {
        let label = items[idx];
        let highlighted = ui.selected_emote.as_deref() == Some(label);
        let (fill, border) = if highlighted {
            ([56, 72, 98, 240], [200, 186, 96, 255])
        } else {
            ([32, 40, 56, 230], [92, 108, 134, 255])
        };
        append_solid_box(part, screen.root, rect, fill, border, scissor);
        push_text(
            part,
            screen.root,
            Arc::from(label),
            [240, 244, 248],
            rect,
            scissor,
        );
    }
}

/// Handles clicks inside the `KUiFaceSelector` / motion picker overlay on the chat panel.
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): hook into host.rs click dispatch.
pub(crate) fn handle_chat_overlay_click(
    shell: &DawnUiShell,
    cursor: PointI,
    ui: &mut ChatUiState,
) -> Option<ChatButtonAction> {
    let (_, items) = chat_picker_items(ui)?;
    let screen = unblocked_chat_screen(shell, cursor)?;
    let root = screen.tree.widget(screen.root)?;
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    let layout = chat_picker_cell_rects(root.absolute, panel_clip, items.len())?;
    if !layout.box_clip.contains(cursor) {
        return None;
    }
    for (idx, _, scissor) in layout.cells {
        if scissor.contains(cursor) {
            let chosen = items[idx].to_owned();
            ui.selected_emote = Some(chosen.clone());
            ui.face_selector_open = false;
            ui.action_menu_open = false;
            return Some(ChatButtonAction::InsertText(chosen));
        }
    }
    Some(ChatButtonAction::Consumed)
}

fn guild_toggle_chip_rect(
    is_legacy: bool,
    root: RectI,
    viewport: (i32, i32),
) -> Option<(RectI, RectI)> {
    if is_legacy {
        return None;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let rect = RectI::new(
        root.x + root.width - GUILD_CHIP_RIGHT_MARGIN - GUILD_CHIP_WIDTH,
        root.y + TAB_BAR_Y_OFFSET,
        GUILD_CHIP_WIDTH,
        TAB_BAR_HEIGHT,
    );
    let scissor = rect.intersect(&root).intersect(&viewport_rect);
    (!scissor.is_empty()).then_some((rect, scissor))
}

fn unblocked_chat_screen(shell: &DawnUiShell, cursor: PointI) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if is_chat_panel_hash(screen.hash) {
            let root = screen.tree.widget(screen.root)?;
            if !root.flags.contains(WidgetFlags::HIDDEN) {
                return Some(screen);
            }
        }
        if screen.tree.hit_test(cursor).is_some() {
            return None;
        }
    }
    None
}

/// Returns `true` when `cursor` hits the `[GUILD]` toggle chip on the top-most unblocked chat panel.
pub(crate) fn hit_guild_toggle_chip(shell: &DawnUiShell, cursor: PointI) -> bool {
    let Some(screen) = unblocked_chat_screen(shell, cursor) else {
        return false;
    };
    let Some(root) = screen.tree.widget(screen.root) else {
        return false;
    };
    guild_toggle_chip_rect(
        screen.hash == LEGACY_CHAT_PANEL_HASH,
        root.absolute,
        shell.viewport(),
    )
    .is_some_and(|(_, scissor)| scissor.contains(cursor))
}

/// Returns `Some(channel_id)` when `cursor` hits a channel tab on the top-most unblocked chat panel.
pub(crate) fn hit_channel_tab(
    shell: &DawnUiShell,
    view: &ChatPanelView,
    cursor: PointI,
    metrics: &dyn TextMetrics,
) -> Option<u32> {
    let screen = unblocked_chat_screen(shell, cursor)?;
    let root = screen.tree.widget(screen.root)?;
    channel_tab_rects(
        screen.hash == LEGACY_CHAT_PANEL_HASH,
        root.absolute,
        shell.viewport(),
        view,
        metrics,
    )
    .into_iter()
    .find(|tab| tab.scissor.contains(cursor))
    .map(|tab| tab.channel.channel_id)
}

fn is_chat_scroll_target(shell: &DawnUiShell, cursor: PointI) -> bool {
    let Some(screen) = unblocked_chat_screen(shell, cursor) else {
        return false;
    };
    if screen.hash == LEGACY_CHAT_PANEL_HASH {
        return screen
            .tree
            .find("ChatRoom_List")
            .and_then(|id| screen.tree.widget(id))
            .is_some_and(|w| w.absolute.contains(cursor));
    }
    screen.tree.hit_test(cursor).is_some()
}

pub(crate) fn visible_line_limit(has_banner: bool) -> usize {
    visible_line_limit_expanded(has_banner, false)
}

pub(crate) fn visible_line_limit_expanded(has_banner: bool, expanded: bool) -> usize {
    let base = if expanded {
        MAX_VISIBLE_LINES + 4
    } else {
        MAX_VISIBLE_LINES
    };
    if has_banner {
        base - 1
    } else {
        base
    }
}

fn apply_scroll_delta(
    scroll_offset: &mut usize,
    total_messages: usize,
    delta_y: f32,
    has_banner: bool,
) -> bool {
    if !delta_y.is_finite() {
        return false;
    }
    let max_scroll = total_messages.saturating_sub(visible_line_limit(has_banner));
    let current = (*scroll_offset).min(max_scroll);
    let steps = delta_y.round() as i32;
    let delta = steps.unsigned_abs() as usize;
    *scroll_offset = if steps > 0 {
        current.saturating_add(delta).min(max_scroll)
    } else if steps < 0 {
        current.saturating_sub(delta)
    } else {
        current
    };
    true
}

/// Returns `Some(tab)` when `cursor` hits one of the 5 filter tabs on the top-most unblocked chat panel.
pub(crate) fn hit_filter_tab(
    shell: &DawnUiShell,
    cursor: PointI,
    metrics: &dyn TextMetrics,
) -> Option<ChatTabFilter> {
    let screen = unblocked_chat_screen(shell, cursor)?;
    let root = screen.tree.widget(screen.root)?;
    filter_tab_rects(
        screen.hash == LEGACY_CHAT_PANEL_HASH,
        root.absolute,
        shell.viewport(),
        metrics,
    )
    .into_iter()
    .find(|tab| tab.scissor.contains(cursor))
    .map(|tab| tab.tab)
}

/// Hit-tests visible chat rows for `<item=g,d,p>` link spans first, falling back to non-empty row sender.
pub(crate) fn hit_chat_message_interaction(
    shell: &DawnUiShell,
    view: &ChatPanelView,
    ui: &ChatUiState,
    cursor: PointI,
    metrics: &dyn TextMetrics,
) -> Option<ChatLogHit> {
    let screen = unblocked_chat_screen(shell, cursor)?;
    let root = screen.tree.widget(screen.root)?;
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if !panel_clip.contains(cursor) {
        return None;
    }

    let is_legacy = screen.hash == LEGACY_CHAT_PANEL_HASH;
    let (log_x, log_y, log_w) = chat_log_bounds(is_legacy, root.absolute);
    let visible = visible_filtered_messages(
        view,
        ui.active_tab,
        ui.scroll_offset,
        ui.status_banner.is_some(),
        false,
    );
    let row_height = chat_row_height(ui);
    for (row_idx, msg) in visible.iter().enumerate() {
        let row_rect = RectI::new(
            log_x,
            log_y + (row_idx as i32) * row_height,
            log_w,
            row_height,
        );
        let row_clip = row_rect.intersect(&panel_clip);
        if !row_clip.contains(cursor) {
            continue;
        }
        let (_, segments) = layout_message_segments(view, ui, msg, row_rect, metrics);
        for seg in segments {
            if let Some((genre, detail, particular)) = seg.link {
                if seg.rect.intersect(&row_clip).contains(cursor) {
                    return Some(ChatLogHit::ItemLink {
                        genre,
                        detail,
                        particular,
                    });
                }
            }
        }
        return message_sender(msg).map(|sender| ChatLogHit::Sender(sender.to_owned()));
    }
    None
}

/// Draws the top-of-screen `KUiNewsMessage` system marquee (`400x16` centered, `Top = 38`).
pub(crate) fn draw_news_marquee(part: &mut DrawList, viewport: (i32, i32), news: &NewsMarqueeView) {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let width = NEWS_MARQUEE_WIDTH.min(viewport_rect.width);
    let left = ((viewport_rect.width - width) / 2).max(0);
    let rect = RectI::new(left, NEWS_MARQUEE_TOP, width, NEWS_MARQUEE_HEIGHT);
    let scissor = rect.intersect(&viewport_rect);
    if scissor.is_empty() {
        return;
    }
    append_solid_box(
        part,
        NEWS_MARQUEE_DRAW_TAG,
        rect,
        [0, 0, 0, 128],
        [64, 96, 76, 180],
        scissor,
    );
    let text_rect = if news.text.chars().count() > 50 {
        let shift = (news.scroll_char_offset as i32).saturating_mul(4);
        RectI::new(rect.x + 4 - shift, rect.y, rect.width + shift, rect.height)
    } else {
        rect
    };
    let h_align = if news.text.chars().count() > 50 { 0 } else { 1 };
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: NEWS_MARQUEE_DRAW_TAG,
        text: Arc::from(news.text.as_str()),
        font: 14,
        color: NEWS_MARQUEE_COLOR,
        border: Some(NEWS_MARQUEE_SHADOW),
        rect: text_rect,
        h_align,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

/// Draws the clicked `<item=g,d,p>` template preview tooltip anchored near `anchor`.
pub(crate) fn draw_item_link_tooltip(
    part: &mut DrawList,
    viewport: (i32, i32),
    anchor: PointI,
    lines: &[TooltipLine],
    metrics: &dyn TextMetrics,
) {
    let _ = draw_item_tooltip_lines(
        part,
        ITEM_LINK_TOOLTIP_DRAW_TAG,
        anchor,
        viewport,
        lines,
        [180, 156, 72, 255],
        metrics,
    );
}

/// Applies mouse-wheel scrollback when the chat panel is the top hit-tested unblocked target.
pub(crate) fn handle_chat_scroll(
    shell: &DawnUiShell,
    view: &ChatPanelView,
    active_tab: ChatTabFilter,
    cursor: PointI,
    delta_y: f32,
    scroll_offset: &mut usize,
    has_banner: bool,
) -> bool {
    if !is_chat_scroll_target(shell, cursor) {
        return false;
    }
    let total = filtered_message_count(view, active_tab);
    apply_scroll_delta(scroll_offset, total, delta_y, has_banner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;

    #[test]
    fn banner_reduces_visible_limit_and_allows_scrolling_to_first_message() {
        assert_eq!(visible_line_limit(false), MAX_VISIBLE_LINES);
        assert_eq!(visible_line_limit(true), MAX_VISIBLE_LINES - 1);

        let mut offset = 0;
        assert!(apply_scroll_delta(&mut offset, 6, 1.0, false));
        assert_eq!(offset, 0);

        assert!(apply_scroll_delta(&mut offset, 6, 1.0, true));
        assert_eq!(offset, 1);

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![chat_panel_layout()]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(CHAT_PANEL_HASH));
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == CHAT_PANEL_HASH)
            .expect("chat screen");
        let view = ChatPanelView {
            channels: Vec::new(),
            messages: (0..6)
                .map(|idx| DeliveredChatMessage {
                    seq: idx as u64,
                    source: ChatMessageSource::System,
                    text: format!("msg-{idx}"),
                })
                .collect(),
            recent_whispers: Vec::new(),
        };
        let ui = ChatUiState {
            scroll_offset: offset,
            status_banner: Some("SEND FAILED: NOT CONNECTED".to_string()),
            ..Default::default()
        };
        let mut draw = DrawList::default();
        draw_chat_overlay(
            screen,
            &mut draw,
            (800, 600),
            &view,
            &ui,
            &jx2_ui::widgets::FixedMetrics { per_char: 8 },
        );
        let drawn: Vec<&str> = draw.texts().map(|t| t.text.as_ref()).collect();
        assert!(drawn.iter().any(|t| t.contains("msg-0")));
        assert!(!drawn.iter().any(|t| t.contains("msg-5")));
    }

    #[test]
    fn message_sender_uses_peer_source_for_outgoing_whisper() {
        let outgoing = DeliveredChatMessage {
            seq: 1,
            source: ChatMessageSource::Whisper {
                source: "Alice".to_string(),
                sender: "LocalHero".to_string(),
                status: 0,
            },
            text: "hi".to_string(),
        };
        assert_eq!(message_sender(&outgoing), Some("Alice"));

        let outgoing_empty_local = DeliveredChatMessage {
            seq: 2,
            source: ChatMessageSource::Whisper {
                source: "Bob".to_string(),
                sender: String::new(),
                status: 0,
            },
            text: "hey".to_string(),
        };
        assert_eq!(message_sender(&outgoing_empty_local), Some("Bob"));
    }

    #[test]
    fn format_message_prefix_and_color_falls_back_for_tong_and_gm_channels() {
        let view = ChatPanelView::default();
        let tong_msg = DeliveredChatMessage {
            seq: 1,
            source: ChatMessageSource::Channel {
                channel_id: TONG_CHANNEL_ID,
                sender: "Chief".to_string(),
                succeeded: true,
            },
            text: "rally".to_string(),
        };
        let (tong_prefix, tong_color) =
            format_message_prefix_and_color(&view, &ChatUiState::default(), &tong_msg);
        assert_eq!(tong_prefix, "[Bang hội] Chief: ");
        assert_eq!(tong_color, ChatChannelKind::Tong.rgb_color());

        let gm_msg = DeliveredChatMessage {
            seq: 2,
            source: ChatMessageSource::Channel {
                channel_id: GM_CHANNEL_ID,
                sender: "Admin".to_string(),
                succeeded: true,
            },
            text: "notice".to_string(),
        };
        let (gm_prefix, gm_color) =
            format_message_prefix_and_color(&view, &ChatUiState::default(), &gm_msg);
        assert_eq!(gm_prefix, "[GM] Admin: ");
        assert_eq!(gm_color, ChatChannelKind::Gm.rgb_color());
    }

    #[test]
    fn cycle_channel_whispers_only_starts_at_first_forward_and_last_backward() {
        let view = ChatPanelView {
            channels: Vec::new(),
            messages: Vec::new(),
            recent_whispers: vec!["Alice".to_string(), "Bob".to_string()],
        };

        let mut forward = ChatUiState::default();
        assert_eq!(
            forward.cycle_channel(&view, 1),
            Some(ChatCycleTarget::Whisper("Alice".to_string()))
        );
        assert_eq!(
            forward.cycle_channel(&view, 1),
            Some(ChatCycleTarget::Whisper("Bob".to_string()))
        );
        assert_eq!(
            forward.cycle_channel(&view, 1),
            Some(ChatCycleTarget::Whisper("Alice".to_string()))
        );

        let mut backward = ChatUiState::default();
        assert_eq!(
            backward.cycle_channel(&view, -1),
            Some(ChatCycleTarget::Whisper("Bob".to_string()))
        );
        assert_eq!(
            backward.cycle_channel(&view, -1),
            Some(ChatCycleTarget::Whisper("Alice".to_string()))
        );
        assert_eq!(
            backward.cycle_channel(&view, -1),
            Some(ChatCycleTarget::Whisper("Bob".to_string()))
        );
    }

    #[test]
    fn cycle_channel_single_whisper_only_returns_none_on_repeat() {
        let view = ChatPanelView {
            channels: Vec::new(),
            messages: Vec::new(),
            recent_whispers: vec!["Alice".to_string()],
        };

        let mut ui = ChatUiState::default();
        assert_eq!(
            ui.cycle_channel(&view, 1),
            Some(ChatCycleTarget::Whisper("Alice".to_string()))
        );
        assert_eq!(ui.cycle_channel(&view, 1), None);
        assert_eq!(ui.cycle_channel(&view, -1), None);
    }

    #[test]
    fn eight_playerbar_buttons_and_face_selector_overlay_work() {
        let view = ChatPanelView {
            channels: Vec::new(),
            messages: (0..12)
                .map(|idx| DeliveredChatMessage {
                    seq: idx as u64,
                    source: ChatMessageSource::System,
                    text: format!("line-{idx}"),
                })
                .collect(),
            recent_whispers: Vec::new(),
        };
        let mut ui = ChatUiState::default();

        assert_eq!(
            handle_chat_script_action(SCRIPT_CHAT_TOGGLE_SIZE, &mut ui, &view),
            Some(ChatButtonAction::Consumed)
        );
        assert!(ui.expanded_log);
        assert_eq!(
            handle_chat_script_action(SCRIPT_CHAT_SCROLL_THUMB, &mut ui, &view),
            Some(ChatButtonAction::Consumed)
        );
        assert_eq!(ui.scroll_offset, 1);
        assert_eq!(
            handle_chat_script_action(SCRIPT_CHAT_TOGGLE_MOTIONS, &mut ui, &view),
            Some(ChatButtonAction::Consumed)
        );
        assert!(ui.action_menu_open);
        assert_eq!(
            handle_chat_script_action(SCRIPT_CHAT_TOGGLE_EMOTES, &mut ui, &view),
            Some(ChatButtonAction::Consumed)
        );
        assert!(ui.face_selector_open);
        assert!(!ui.action_menu_open);
        assert_eq!(
            handle_chat_script_action(SCRIPT_CHAT_TOGGLE_FIGHT_MODE, &mut ui, &view),
            Some(ChatButtonAction::ToggleFightMode(true))
        );
        assert_eq!(
            handle_chat_script_action(SCRIPT_CHAT_TOGGLE_MOTION_STATE, &mut ui, &view),
            Some(ChatButtonAction::ToggleMotionRun(true))
        );
        assert_eq!(
            handle_chat_script_action(SCRIPT_CHAT_TOGGLE_FRIENDS, &mut ui, &view),
            Some(ChatButtonAction::OpenTarget("friend"))
        );
        assert_eq!(
            handle_chat_script_action(SCRIPT_CHAT_TOGGLE_MERIDIAN, &mut ui, &view),
            Some(ChatButtonAction::OpenTarget("meridian"))
        );

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![chat_panel_layout()]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(CHAT_PANEL_HASH));
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == CHAT_PANEL_HASH)
            .expect("chat screen");
        let mut draw = DrawList::default();
        draw_chat_overlay(
            screen,
            &mut draw,
            (800, 600),
            &view,
            &ui,
            &jx2_ui::widgets::FixedMetrics { per_char: 8 },
        );
        let emote_cmd = draw
            .texts()
            .find(|t| t.text.as_ref() == CHAT_FACE_EMOTES[0])
            .expect("KUiFaceSelector must render first emote");
        let click_pos = emote_cmd.rect.center();
        assert_eq!(
            handle_chat_overlay_click(&shell, click_pos, &mut ui),
            Some(ChatButtonAction::InsertText(CHAT_FACE_EMOTES[0].to_owned()))
        );
        assert!(!ui.face_selector_open);
        assert_eq!(ui.selected_emote.as_deref(), Some(CHAT_FACE_EMOTES[0]));

        // Clicking inside box_clip outside cells consumes click without closing or falling through.
        ui.face_selector_open = true;
        let screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == CHAT_PANEL_HASH)
            .expect("chat screen");
        let root = screen.tree.widget(screen.root).unwrap().absolute;
        let layout = chat_picker_cell_rects(root, root, CHAT_FACE_EMOTES.len()).unwrap();
        let header_pos = PointI::new(layout.box_clip.x + 10, layout.box_clip.y + 4);
        assert_eq!(
            handle_chat_overlay_click(&shell, header_pos, &mut ui),
            Some(ChatButtonAction::Consumed)
        );
        assert!(ui.face_selector_open);

        // When earlier cells are clipped out, surviving cell retains its original item index.
        let clipped_panel = RectI::new(
            layout.box_rect.x + 6 + 56 * 2,
            layout.box_rect.y + 20 + 6 + 20,
            layout.box_rect.width,
            layout.box_rect.height,
        );
        let clipped_layout =
            chat_picker_cell_rects(root, clipped_panel, CHAT_FACE_EMOTES.len()).unwrap();
        assert!(!clipped_layout.cells.is_empty());
        let (first_visible_idx, _, _) = clipped_layout.cells[0];
        assert!(first_visible_idx > 0);
        assert_eq!(first_visible_idx, 6);
    }
}
