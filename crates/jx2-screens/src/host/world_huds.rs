use super::ui_helpers::find_section_ci;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::minimap::{hide_widget, set_widget_button, splice_draw_list};
use jx2_app::{GameSession, NewsMarqueeView};
use jx2_ui::{
    DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI, SpriteKey, UiQuad,
    UiTextCmd, WidgetFlags, WndClass,
};

pub const LEGACY_SYS_MSG_CENTRE_HASH: u32 = 0x10a1_c4b0;
pub const SYS_MSG_SLOT_COUNT: usize = 7;
pub const SYS_MSG_EXPIRY_MS: u32 = 30_000;
const SYS_MSG_ICON_NAMES: [&str; SYS_MSG_SLOT_COUNT] = [
    "MsgIcon_1",
    "MsgIcon_2",
    "MsgIcon_3",
    "MsgIcon_4",
    "MsgIcon_5",
    "MsgIcon_6",
    "MsgIcon_7",
];
const SYS_MSG_CENTRE_CHILDREN: [&str; 8] = [
    "MsgText",
    "MsgIcon_1",
    "MsgIcon_2",
    "MsgIcon_3",
    "MsgIcon_4",
    "MsgIcon_5",
    "MsgIcon_6",
    "MsgIcon_7",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SysMsgCategory {
    PartyInvite,
    LevelUp,
    TradeInvite,
    FriendRequest,
    QuestNotice,
    GuildNotice,
    Other,
}

impl SysMsgCategory {
    pub const fn slot_index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysMsgEntry {
    pub category: SysMsgCategory,
    pub dedup_key: u64,
    pub preview_text: String,
    pub created_ms: u32,
    pub expires_after_ms: Option<u32>,
}

#[derive(Debug, Default, Clone)]
pub struct SysMsgCentreState {
    slots: [Option<SysMsgEntry>; SYS_MSG_SLOT_COUNT],
    hovered_slot: Option<usize>,
    dismissed_keys: HashSet<(SysMsgCategory, u64)>,
}

impl SysMsgCentreState {
    pub fn push(
        &mut self,
        category: SysMsgCategory,
        dedup_key: u64,
        preview_text: impl Into<String>,
        now_ms: u32,
    ) -> bool {
        let idx = category.slot_index();
        if self.dismissed_keys.contains(&(category, dedup_key))
            || self.slots[idx]
                .as_ref()
                .is_some_and(|e| e.dedup_key == dedup_key)
        {
            return false;
        }
        self.slots[idx] = Some(SysMsgEntry {
            category,
            dedup_key,
            preview_text: preview_text.into(),
            created_ms: now_ms,
            expires_after_ms: Some(SYS_MSG_EXPIRY_MS),
        });
        true
    }

    pub fn expire(&mut self, now_ms: u32) -> bool {
        let mut changed = false;
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            if slot.as_ref().is_some_and(|e| {
                e.expires_after_ms
                    .is_some_and(|ttl| now_ms.saturating_sub(e.created_ms) >= ttl)
            }) {
                // Session-backed notices need to stay dismissed while their source remains live.
                if let Some(entry) = slot.take() {
                    if matches!(
                        entry.category,
                        SysMsgCategory::PartyInvite
                            | SysMsgCategory::TradeInvite
                            | SysMsgCategory::Other
                            | SysMsgCategory::LevelUp
                    ) {
                        self.dismissed_keys
                            .insert((entry.category, entry.dedup_key));
                    }
                }
                if self.hovered_slot == Some(idx) {
                    self.hovered_slot = None;
                }
                changed = true;
            }
        }
        changed
    }

    pub fn dismiss_slot(&mut self, idx: usize) -> Option<SysMsgEntry> {
        let entry = self.slots.get_mut(idx)?.take()?;
        self.dismissed_keys
            .insert((entry.category, entry.dedup_key));
        if self.hovered_slot == Some(idx) {
            self.hovered_slot = None;
        }
        Some(entry)
    }

    pub fn retain_live_source(&mut self, category: SysMsgCategory, live_key: Option<u64>) -> bool {
        self.dismissed_keys
            .retain(|&(cat, key)| cat != category || live_key == Some(key));
        let idx = category.slot_index();
        if self.slots[idx]
            .as_ref()
            .is_some_and(|e| live_key != Some(e.dedup_key))
        {
            self.slots[idx] = None;
            if self.hovered_slot == Some(idx) {
                self.hovered_slot = None;
            }
            return true;
        }
        false
    }

    pub fn set_hovered_slot(&mut self, idx: Option<usize>) -> bool {
        let valid = idx.filter(|&i| self.slots.get(i).and_then(Option::as_ref).is_some());
        if self.hovered_slot == valid {
            return false;
        }
        self.hovered_slot = valid;
        true
    }

    pub fn hovered_preview(&self) -> Option<&str> {
        self.hovered_slot
            .and_then(|i| self.slots.get(i)?.as_ref())
            .map(|e| e.preview_text.as_str())
    }

    pub fn slot(&self, idx: usize) -> Option<&SysMsgEntry> {
        self.slots.get(idx).and_then(Option::as_ref)
    }
}

pub fn prepare_legacy_sys_msg_centre_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_SYS_MSG_CENTRE_HASH;
    reparent_known_children(doc, "Main", &SYS_MSG_CENTRE_CHILDREN);
}

// Shipped [MsgText] and [MsgIcon_1..7] are untyped WndWindow; promote and hide until queued.
pub fn bind_legacy_sys_msg_centre_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_SYS_MSG_CENTRE_HASH {
        return;
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.remove(WidgetFlags::DUMMY);
        root.flags.insert(WidgetFlags::PENETRABLE);
    }
    if let Some(w) = screen
        .tree
        .find("MsgText")
        .and_then(|id| screen.tree.widget_mut(id))
    {
        w.class = WndClass::WndText;
        w.flags.remove(WidgetFlags::DUMMY);
        w.flags.insert(WidgetFlags::HIDDEN);
        w.props.insert("$Text", RawValue::text(""));
    }
    for name in SYS_MSG_ICON_NAMES {
        set_widget_button(screen, name, None);
        hide_widget(screen, name);
    }
}

// Offset active icons by -24px horizontally so stacked INI slots (44,24,23,26) never occlude each other.
pub fn sync_sys_msg_centre_hud(screen: &mut OpenScreen, state: &SysMsgCentreState) {
    if screen.hash != LEGACY_SYS_MSG_CENTRE_HASH {
        return;
    }
    let mut active_idx = 0i32;
    for (slot_idx, name) in SYS_MSG_ICON_NAMES.iter().enumerate() {
        let Some(w) = screen
            .tree
            .find(name)
            .and_then(|id| screen.tree.widget_mut(id))
        else {
            continue;
        };
        if state.slot(slot_idx).is_some() {
            w.local = RectI::new(44 - active_idx * 24, 24, 23, 26);
            w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY);
            w.flags.insert(WidgetFlags::INTERACTIVE);
            active_idx += 1;
        } else {
            w.flags.insert(WidgetFlags::HIDDEN);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }
    if let Some(w) = screen
        .tree
        .find("MsgText")
        .and_then(|id| screen.tree.widget_mut(id))
    {
        match state.hovered_preview().filter(|t| !t.trim().is_empty()) {
            Some(text) => {
                w.props.insert("$Text", RawValue::text(text));
                w.flags.remove(WidgetFlags::HIDDEN);
            }
            None => {
                w.props.insert("$Text", RawValue::text(""));
                w.flags.insert(WidgetFlags::HIDDEN);
            }
        }
    }
    screen.tree.reflow();
}

pub fn sys_msg_slot_at_point(screen: &OpenScreen, point: PointI) -> Option<usize> {
    if screen.hash != LEGACY_SYS_MSG_CENTRE_HASH {
        return None;
    }
    SYS_MSG_ICON_NAMES
        .iter()
        .enumerate()
        .find_map(|(idx, name)| {
            let w = screen.tree.widget(screen.tree.find(name)?)?;
            (!w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.contains(point)).then_some(idx)
        })
}

pub const LEGACY_SYSTEM_STATUS_HASH: u32 = 0x3c92_c2b5;
pub const LEGACY_GATHER_PROGRESS_HASH: u32 = 0xcef6_b2cb;
pub const LEGACY_INTERACTIVE_BAR_HASH: u32 = 0xf9a4_d907;
pub const LEGACY_ANTI_ENTHRALLMENT_HASH: u32 = 0x36ef_9c50; // \ui\第三版\防沉迷系统界面.ini
pub const LEGACY_EQUIP_REPAIR_ALERT_HASH: u32 = 0xc406_d7c3; // \ui\第三版\修理警报.ini
pub const LEGACY_CARRY_ALERT_HASH: u32 = 0x2be1_a9ab; // \ui\第三版\负重警报.ini
pub const SCRIPT_ANTI_ENTHRALLMENT_CLICK: &str = "AntiEnthrallmentClick()";
pub const LEGACY_COMPOSE_PROGRESS_HASH: u32 = 0x0d8e_fa20; // \ui\第三版\主界面-合成进度条.ini
pub const LEGACY_NOTICE_FUNC_ZONE_HASH: u32 = 0xd0b4_7632; // \ui\第三版\窗口信息提示区.ini

pub const LEGACY_NEWS_MESSAGE_HASH: u32 = 0xffda_ff4f;
pub const LEGACY_DEFAULT_MESSAGE_HASH: u32 = 0x50fd_b2f3;

const NEWS_MESSAGE_DEFAULT_COLOR: &str = "166,255,202";
const NEWS_MESSAGE_DEFAULT_SHADOW: &str = "0,0,0";
const NEWS_MESSAGE_SCROLL_CHARS: usize = 50;

pub const SCRIPT_NOTICE_3V3: &str = "Open([[3v3]])";
pub const SCRIPT_NOTICE_TONG_MELEE: &str = "Open([[battlefield]])";
pub const SCRIPT_NOTICE_TIAN_MEN_ZHEN: &str = "Open([[topscore]])";
pub const SCRIPT_NOTICE_ONE_ROAD_BATTLE: &str = "Open([[topscore]])";

const DEFAULT_COMPOSE_LABEL: &str = "Hợp thành";

const COMPOSE_PROGRESS_CHILD_SECTIONS: [&str; 2] = ["ProgressBar", "txtLabel"];
const NOTICE_FUNC_ZONE_BUTTONS: [(&str, &str); 4] = [
    ("Btn3V3", SCRIPT_NOTICE_3V3),
    ("BtnTongMelee", SCRIPT_NOTICE_TONG_MELEE),
    ("BtnTianMenZhen", SCRIPT_NOTICE_TIAN_MEN_ZHEN),
    ("BtnOneRoadBattle", SCRIPT_NOTICE_ONE_ROAD_BATTLE),
];

pub const SCRIPT_INTERACTIVE_EXPAND: &str = "InteractiveBarExpand()";
pub const SCRIPT_INTERACTIVE_UNEXPAND: &str = "InteractiveBarUnexpand()";
pub const SCRIPT_INTERACTIVE_TRADE: &str = "InteractiveBarTrade()";
pub const SCRIPT_INTERACTIVE_PARTY: &str = "InteractiveBarParty()";
pub const SCRIPT_INTERACTIVE_ADD_FRIEND: &str = "InteractiveBarAddFriend()";
pub const SCRIPT_INTERACTIVE_STALL: &str = "InteractiveBarStall()";
pub const SCRIPT_INTERACTIVE_VIEW_EQUIP: &str = "Open([[viewequip]])";
pub const SCRIPT_INTERACTIVE_FOLLOW: &str = "InteractiveBarFollow()";
pub const SCRIPT_INTERACTIVE_WHISPER: &str = "InteractiveBarWhisper()";
pub const SCRIPT_INTERACTIVE_BATTLEFIELD: &str = "Open([[battlefield]])";
// Avoid colliding with options.rs SCRIPT_OPT_HELP ("Open([[help]])").
pub const SCRIPT_INTERACTIVE_HELP: &str = "InteractiveBarHelp()";
pub const SCRIPT_INTERACTIVE_DAILY_GUIDE: &str = "Open([[dailyguide]])";
pub const SCRIPT_INTERACTIVE_STATE_CHESS: &str = "Open([[statechess]])";

const DEFAULT_REALM_TITLE: &str = "VLTK2";
const SYSTEM_STATUS_CHILD_SECTIONS: [&str; 1] = ["txtGameTitle"];
const GATHER_PROGRESS_CHILD_SECTIONS: [&str; 2] = ["ProgressBar", "TxtDiscrib"];
const INTERACTIVE_BAR_REPARENT_SECTIONS: [&str; 2] = ["BntJiaoHu", "ImgEnergyProcess"];
const INTERACTIVE_BAR_STRIPPED_SECTIONS: [&str; 2] = ["UiConfig", "test"];
// See docs/evidence/world-entry-huds-and-status-bar-parity.md §4.1.
const INTERACTIVE_BAR_HIDDEN_WIDGETS: [&str; 2] = ["BntJiaoHu", "BntJiaoHu8"];
const ANTI_ENTHRALLMENT_BUTTONS: [&str; 3] =
    ["BtnStatusNormal", "BtnStatusTired", "BtnStatusForbid"];
const DEFAULT_CARRY_ALERT_TIP: &str = "Hành trang đã đầy, không thể thi triển võ công!";
const INTERACTIVE_BAR_BOUND_BUTTONS: [(&str, &str); 10] = [
    ("BntJiaoHu1", SCRIPT_INTERACTIVE_TRADE),
    ("BntJiaoHu2", SCRIPT_INTERACTIVE_PARTY),
    ("BntJiaoHu3", SCRIPT_INTERACTIVE_ADD_FRIEND),
    ("BntJiaoHu4", SCRIPT_INTERACTIVE_STALL),
    ("BntJiaoHu5", SCRIPT_INTERACTIVE_VIEW_EQUIP),
    ("BntJiaoHu6", SCRIPT_INTERACTIVE_FOLLOW),
    ("BntJiaoHu7", SCRIPT_INTERACTIVE_WHISPER),
    ("BntJiaoHu10", SCRIPT_INTERACTIVE_HELP),
    ("BtnJXDailyGuide", SCRIPT_INTERACTIVE_DAILY_GUIDE),
    ("BntStateChess", SCRIPT_INTERACTIVE_STATE_CHESS),
];

fn reparent_known_children(doc: &mut LayoutDoc, root_name: &str, child_names: &[&str]) {
    let Some(root_idx) = find_section_ci(doc, root_name).or(doc.root) else {
        return;
    };
    let main_name = Arc::clone(&doc.sections[root_idx].name);
    for (idx, sec) in doc.sections.iter_mut().enumerate() {
        if idx == root_idx || sec.parent_index.is_some() {
            continue;
        }
        if child_names
            .iter()
            .any(|name| sec.name.eq_ignore_ascii_case(name))
        {
            sec.parent = Some(Arc::clone(&main_name));
            sec.parent_index = Some(root_idx);
            sec.implicit_parent = false;
            sec.explicit
                .insert("._Parent", RawValue::text(main_name.as_ref()));
            if let Some(resolved) = sec.resolved.as_mut() {
                resolved.insert("._Parent", RawValue::text(main_name.as_ref()));
            }
        }
    }
    doc.root = Some(root_idx);
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §4.
pub fn prepare_legacy_system_status_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_SYSTEM_STATUS_HASH;
    reparent_known_children(doc, "Main", &SYSTEM_STATUS_CHILD_SECTIONS);
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §4.
pub fn prepare_legacy_gather_progress_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_GATHER_PROGRESS_HASH;
    reparent_known_children(doc, "Main", &GATHER_PROGRESS_CHILD_SECTIONS);
}

// Preserve the shipped AutoAglin and axis settings. See docs/evidence/world-entry-huds-and-status-bar-parity.md §3.6.
pub fn prepare_legacy_news_message_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_NEWS_MESSAGE_HASH;
}

pub fn bind_legacy_news_message_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_NEWS_MESSAGE_HASH {
        return;
    }
    if let Some(widget) = screen.tree.widget_mut(screen.root) {
        // The shipped untyped root needs WndText to emit news through the widget renderer.
        widget.class = WndClass::WndText;
        widget.flags.remove(WidgetFlags::DUMMY);
        widget.flags.insert(WidgetFlags::HIDDEN);
        // WndText uses different color keys from KUiNewsMessage.
        if widget.props.get_color("Color").is_none() {
            let color = widget
                .props
                .get_text("TextColor")
                .map(|value| value.into_owned())
                .unwrap_or_else(|| NEWS_MESSAGE_DEFAULT_COLOR.to_string());
            widget.props.insert("Color", RawValue::text(color));
        }
        if widget.props.get_color("BorderColor").is_none() {
            let shadow = widget
                .props
                .get_text("ShadowColor")
                .map(|value| value.into_owned())
                .unwrap_or_else(|| NEWS_MESSAGE_DEFAULT_SHADOW.to_string());
            widget.props.insert("BorderColor", RawValue::text(shadow));
        }
        widget.props.insert("VAlign", RawValue::text("1"));
        widget.props.insert("HAlign", RawValue::text("1"));
    }
}

pub fn sync_news_message_hud(screen: &mut OpenScreen, news: Option<&NewsMarqueeView>) {
    if screen.hash != LEGACY_NEWS_MESSAGE_HASH {
        return;
    }
    let Some(widget) = screen.tree.widget_mut(screen.root) else {
        return;
    };
    let Some(news) = news.filter(|news| !news.text.trim().is_empty()) else {
        widget.props.insert("$Text", RawValue::text(""));
        widget.flags.insert(WidgetFlags::HIDDEN);
        return;
    };
    let is_long = news.text.chars().count() > NEWS_MESSAGE_SCROLL_CHARS;
    let visible: String = if is_long {
        news.text.chars().skip(news.scroll_char_offset).collect()
    } else {
        news.text.clone()
    };
    widget.props.insert("$Text", RawValue::text(visible));
    widget
        .props
        .insert("HAlign", RawValue::text(if is_long { "0" } else { "1" }));
    widget.flags.remove(WidgetFlags::HIDDEN);
}

fn relink_layout_parents(doc: &mut LayoutDoc, root_name: &str) {
    let count = doc.sections.len();
    let mut name_to_index: HashMap<String, usize> = HashMap::with_capacity(count);
    for (idx, sec) in doc.sections.iter().enumerate() {
        name_to_index
            .entry(sec.name.to_ascii_lowercase())
            .or_insert(idx);
    }

    for sec in &mut doc.sections {
        sec.parent_index = None;
        sec.implicit_parent = false;
    }

    for idx in 0..count {
        let Some(parent_name) = doc.sections[idx].parent.as_deref() else {
            continue;
        };
        if let Some(&parent_idx) = name_to_index.get(&parent_name.to_ascii_lowercase()) {
            if parent_idx != idx {
                doc.sections[idx].parent_index = Some(parent_idx);
            }
        }
    }

    for idx in 0..count {
        let mut current = doc.sections[idx].parent_index;
        let mut steps = 0usize;
        while let Some(parent) = current {
            if parent == idx || steps > count {
                doc.sections[idx].parent_index = None;
                break;
            }
            steps += 1;
            current = doc.sections[parent].parent_index;
        }
    }

    doc.root = find_section_ci(doc, root_name).or_else(|| {
        doc.sections
            .iter()
            .position(|sec| sec.parent_index.is_none())
    });
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §4.
pub fn prepare_legacy_interactive_bar_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_INTERACTIVE_BAR_HASH;
    let show_counter = find_section_ci(doc, "UiConfig")
        .and_then(|i| {
            let s = &doc.sections[i];
            s.resolved
                .as_ref()
                .and_then(|b| b.get_i32("IsShowCounter"))
                .or_else(|| s.explicit.get_i32("IsShowCounter"))
        })
        .unwrap_or(0)
        != 0;
    doc.sections.retain(|sec| {
        !INTERACTIVE_BAR_STRIPPED_SECTIONS
            .iter()
            .any(|name| sec.name.eq_ignore_ascii_case(name))
    });
    if let Some(root_idx) = find_section_ci(doc, "WndMain") {
        // PAK authors XAglinType=0 but hardcodes 544+(W-800) in _01..03; right-anchor it (evidence §2).
        let root = &mut doc.sections[root_idx];
        for bag in std::iter::once(&mut root.explicit).chain(root.resolved.iter_mut()) {
            bag.insert("XAglinType", RawValue::text("1"));
            bag.insert(
                "_IsShowCounter",
                RawValue::text(if show_counter { "1" } else { "0" }),
            );
        }
        let main_name = Arc::clone(&doc.sections[root_idx].name);
        for (idx, sec) in doc.sections.iter_mut().enumerate() {
            if idx == root_idx || sec.parent.is_some() {
                continue;
            }
            if INTERACTIVE_BAR_REPARENT_SECTIONS
                .iter()
                .any(|name| sec.name.eq_ignore_ascii_case(name))
            {
                sec.parent = Some(Arc::clone(&main_name));
                sec.explicit
                    .insert("._Parent", RawValue::text(main_name.as_ref()));
                if let Some(resolved) = sec.resolved.as_mut() {
                    resolved.insert("._Parent", RawValue::text(main_name.as_ref()));
                }
            }
        }
    }
    relink_layout_parents(doc, "WndMain");
}

// See docs/evidence/world-entry-huds-and-status-bar-parity.md §3.2-§3.4.
pub fn prepare_legacy_anti_enthrallment_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_ANTI_ENTHRALLMENT_HASH;
    reparent_known_children(doc, "Main", &ANTI_ENTHRALLMENT_BUTTONS);
}

// See docs/evidence/world-entry-huds-and-status-bar-parity.md §3.3.
pub fn prepare_legacy_equip_repair_alert_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_EQUIP_REPAIR_ALERT_HASH;
}

// See docs/evidence/world-entry-huds-and-status-bar-parity.md §3.4.
pub fn prepare_legacy_carry_alert_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_CARRY_ALERT_HASH;
}

pub fn bind_legacy_system_status_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_SYSTEM_STATUS_HASH {
        return;
    }
    if let Some(id) = screen.tree.find("txtGameTitle") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndText;
            w.flags.remove(WidgetFlags::DUMMY);
        }
    }
}

pub fn bind_legacy_gather_progress_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_GATHER_PROGRESS_HASH {
        return;
    }
    if let Some(id) = screen.tree.find("TxtDiscrib") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndText;
            w.flags.remove(WidgetFlags::DUMMY);
        }
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.insert(WidgetFlags::HIDDEN);
    }
}

// See docs/evidence/world-entry-huds-and-status-bar-parity.md §3.2.
pub fn bind_legacy_anti_enthrallment_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_ANTI_ENTHRALLMENT_HASH {
        return;
    }
    for btn in ANTI_ENTHRALLMENT_BUTTONS {
        set_widget_button(screen, btn, Some(SCRIPT_ANTI_ENTHRALLMENT_CLICK));
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DISABLED | WidgetFlags::DUMMY);
                w.flags.insert(WidgetFlags::HIDDEN);
                w.flags.remove(WidgetFlags::INTERACTIVE);
            }
        }
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.insert(WidgetFlags::HIDDEN);
    }
}

// See docs/evidence/world-entry-huds-and-status-bar-parity.md §3.3.
pub fn bind_legacy_equip_repair_alert_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_EQUIP_REPAIR_ALERT_HASH {
        return;
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.remove(WidgetFlags::DUMMY);
        root.flags.insert(WidgetFlags::HIDDEN);
    }
}

// See docs/evidence/world-entry-huds-and-status-bar-parity.md §3.4.
pub fn bind_legacy_carry_alert_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_CARRY_ALERT_HASH {
        return;
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        let tip = root
            .props
            .get_bytes("Tip")
            .map(|raw| jx2_text::tcvn3_to_utf8(raw).into_owned())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_CARRY_ALERT_TIP.to_owned());
        root.props.insert("$Tip", RawValue::text(tip));
        root.flags.remove(WidgetFlags::DUMMY);
        root.flags.insert(WidgetFlags::HIDDEN);
    }
}

fn set_interactive_bar_toggle_button(
    screen: &mut OpenScreen,
    name: &str,
    script: &str,
    visible: bool,
) {
    set_widget_button(screen, name, Some(script));
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.set(WidgetFlags::HIDDEN, !visible);
            w.flags.set(WidgetFlags::INTERACTIVE, visible);
        }
    }
}

pub fn bind_legacy_interactive_bar_widgets(screen: &mut OpenScreen, expanded: bool) {
    if screen.hash != LEGACY_INTERACTIVE_BAR_HASH {
        return;
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        if root.flags.contains(WidgetFlags::DUMMY) {
            root.flags.remove(WidgetFlags::DUMMY);
            root.flags.insert(WidgetFlags::PENETRABLE);
        }
    }
    for name in INTERACTIVE_BAR_HIDDEN_WIDGETS {
        hide_widget(screen, name);
    }
    for meta in INTERACTIVE_BAR_STRIPPED_SECTIONS {
        hide_widget(screen, meta);
    }
    set_interactive_bar_toggle_button(screen, "BtnUnexpand", SCRIPT_INTERACTIVE_UNEXPAND, expanded);
    set_interactive_bar_toggle_button(screen, "BtnExpand", SCRIPT_INTERACTIVE_EXPAND, !expanded);

    for (btn, script) in INTERACTIVE_BAR_BOUND_BUTTONS {
        set_widget_button(screen, btn, Some(script));
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DISABLED | WidgetFlags::DUMMY);
                w.flags.set(WidgetFlags::HIDDEN, !expanded);
                w.flags.set(WidgetFlags::INTERACTIVE, expanded);
            }
        }
    }
    // BntJiaoHu9 starts hidden on init (0x00674040(10, 1)) until battlefield state is active.
    sync_interactive_bar_battlefield_button(screen, false, expanded);
    if let Some(energy_id) = screen.tree.find("ImgEnergyProcess") {
        if let Some(w) = screen.tree.widget_mut(energy_id) {
            w.class = WndClass::WndImage;
            w.flags.remove(WidgetFlags::DUMMY);
        }
    }
    sync_interactive_bar_life_energy(screen, None, expanded, false);
}

pub fn sync_interactive_bar_battlefield_button(
    screen: &mut OpenScreen,
    battlefield_active: bool,
    expanded: bool,
) {
    if screen.hash != LEGACY_INTERACTIVE_BAR_HASH {
        return;
    }
    let visible = battlefield_active && expanded;
    set_widget_button(screen, "BntJiaoHu9", Some(SCRIPT_INTERACTIVE_BATTLEFIELD));
    if let Some(id) = screen.tree.find("BntJiaoHu9") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.remove(WidgetFlags::DISABLED | WidgetFlags::DUMMY);
            w.flags.set(WidgetFlags::HIDDEN, !visible);
            w.flags.set(WidgetFlags::INTERACTIVE, visible);
        }
    }
}

pub fn interactive_bar_show_counter(screen: &OpenScreen) -> bool {
    screen
        .tree
        .widget(screen.root)
        .and_then(|w| w.props.get_i32("_IsShowCounter"))
        .unwrap_or(0)
        != 0
}

pub fn sync_interactive_bar_life_energy(
    screen: &mut OpenScreen,
    energy: Option<(i32, i32, u32)>,
    expanded: bool,
    show_counter: bool,
) {
    if screen.hash != LEGACY_INTERACTIVE_BAR_HASH {
        return;
    }
    let valid = energy.filter(|&(cur, max, _)| expanded && max > 0 && cur >= 0);
    let visible = valid.is_some();
    if let Some(w) = screen
        .tree
        .find("BtnEnergy")
        .and_then(|id| screen.tree.widget_mut(id))
    {
        w.flags.set(WidgetFlags::HIDDEN, !visible);
    }
    if let Some(w) = screen
        .tree
        .find("ImgEnergyProcess")
        .and_then(|id| screen.tree.widget_mut(id))
    {
        w.class = WndClass::WndImage;
        w.flags.remove(WidgetFlags::DUMMY);
        w.flags.set(WidgetFlags::HIDDEN, !visible);
        if let Some((cur, max, ticks)) = valid {
            let mut frame =
                ((f64::from(cur.min(max)) / f64::from(max)) * 18.0 - 1.0).floor() as i32;
            if cur > 0 && frame < 1 {
                frame = 1;
            }
            w.props
                .insert("Frame", RawValue::text(frame.clamp(0, 17).to_string()));
            w.props
                .insert("_EnergyLabel", RawValue::text(format!("{cur}/{max}")));
            let timer = if show_counter && cur < max {
                let total_secs = ticks / 18;
                format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
            } else {
                String::new()
            };
            w.props.insert("_EnergyTimer", RawValue::text(timer));
        } else {
            w.props.insert("_EnergyLabel", RawValue::text(""));
            w.props.insert("_EnergyTimer", RawValue::text(""));
        }
    }
}

pub fn draw_interactive_bar_overlay(screen: &OpenScreen, part: &mut DrawList) {
    if screen.hash != LEGACY_INTERACTIVE_BAR_HASH {
        return;
    }
    let Some(img_id) = screen.tree.find("ImgEnergyProcess") else {
        return;
    };
    let Some(widget) = screen.tree.widget(img_id) else {
        return;
    };
    if widget.flags.contains(WidgetFlags::HIDDEN)
        || widget.absolute.is_empty()
        || widget.clip.is_empty()
    {
        return;
    }
    for (prop, h_align) in [("_EnergyLabel", 2u8), ("_EnergyTimer", 0u8)] {
        if let Some(text) = widget.props.get_text(prop).filter(|s| !s.is_empty()) {
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: img_id,
                text: Arc::from(text.as_ref()),
                font: 12,
                color: [255, 255, 255],
                border: Some([0, 0, 0]),
                rect: widget.absolute,
                h_align,
                v_align: 1,
                multiline: false,
                row_space: 0,
                scissor: widget.clip,
            }));
            part.stats.texts += 1;
        }
    }
}

pub fn sync_system_status_hud(screen: &mut OpenScreen, realm_name: Option<&str>) {
    if screen.hash != LEGACY_SYSTEM_STATUS_HASH {
        return;
    }
    let title = realm_name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(DEFAULT_REALM_TITLE);
    if let Some(id) = screen.tree.find("txtGameTitle") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("$Text", RawValue::text(title));
        }
    }
}

// See docs/evidence/world-entry-huds-and-status-bar-parity.md §3.2-§3.4.
#[must_use]
pub fn local_anti_addiction(session: &GameSession) -> jx2_protocol::AntiAddictionState {
    session
        .sim
        .world
        .local_player
        .and_then(|key| session.sim.world.get(key))
        .map(|ent| ent.player_normal_sync_mirror.anti_addiction)
        .unwrap_or_default()
}

#[must_use]
pub fn anti_enthrallment_stage_message(online_secs: u32) -> &'static str {
    if online_secs < 10_800 {
        "Bạn đang ở giai đoạn lành mạnh."
    } else if online_secs < 18_000 {
        "Bạn đang ở giai đoạn mệt mỏi, hãy chú ý nghỉ ngơi"
    } else {
        "Bạn đang ở giai đoạn không lành mạnh, hãy nhanh chóng rời mạng nghỉ ngơi"
    }
}

pub fn sync_anti_enthrallment_hud(screen: &mut OpenScreen, session: &GameSession) {
    if screen.hash != LEGACY_ANTI_ENTHRALLMENT_HASH {
        return;
    }
    let aa = local_anti_addiction(session);
    let visible = aa.kind != 0;
    let active_btn = if aa.value_lo < 10_800 {
        "BtnStatusNormal"
    } else if aa.value_lo < 18_000 {
        "BtnStatusTired"
    } else {
        "BtnStatusForbid"
    };
    let tip = format!(
        "Đã Online: {} giờ {} phút\n Rời mạng: {} giờ {} phút",
        aa.value_lo / 3600,
        (aa.value_lo % 3600) / 60,
        aa.value_hi / 3600,
        (aa.value_hi % 3600) / 60,
    );
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.set(WidgetFlags::HIDDEN, !visible);
        root.props.insert("$Tip", RawValue::text(tip.clone()));
    }
    for btn in ANTI_ENTHRALLMENT_BUTTONS {
        let is_active = visible && btn == active_btn;
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, !is_active);
                w.flags.set(WidgetFlags::INTERACTIVE, is_active);
                w.props.insert("$Tip", RawValue::text(tip.clone()));
            }
        }
    }
}

pub fn sync_equip_repair_alert_hud(screen: &mut OpenScreen, session: &GameSession) {
    if screen.hash != LEGACY_EQUIP_REPAIR_ALERT_HASH {
        return;
    }
    let Some(root) = screen.tree.widget_mut(screen.root) else {
        return;
    };
    let yellow = root.props.get_i32("Yellow").unwrap_or(15);
    let red = root.props.get_i32("Red").unwrap_or(5);
    match session.min_equipped_durability_pct() {
        Some((pct, name)) if pct <= yellow => {
            let (frame, tip) = if pct <= red {
                ("1", format!("{name} của bạn sắp hỏng rồi!"))
            } else {
                (
                    "0",
                    format!("Bạn cảm thấy {name} của bạn có một số vết nứt."),
                )
            };
            root.props.insert("Frame", RawValue::text(frame));
            root.props.insert("$Tip", RawValue::text(tip));
            root.flags.remove(WidgetFlags::HIDDEN);
        }
        _ => root.flags.insert(WidgetFlags::HIDDEN),
    }
}

pub fn sync_carry_alert_hud(screen: &mut OpenScreen, session: &GameSession) {
    if screen.hash != LEGACY_CARRY_ALERT_HASH {
        return;
    }
    let Some(root) = screen.tree.widget_mut(screen.root) else {
        return;
    };
    let threshold = root.props.get_i32("Percent").unwrap_or(95).max(0) as u32;
    let visible = session
        .carry_weight_pct()
        .is_some_and(|pct| pct >= threshold);
    root.flags.set(WidgetFlags::HIDDEN, !visible);
}

fn mask_splice_index(screen: &OpenScreen, label_widget: &str, part: &DrawList) -> usize {
    let Some(txt_id) = screen.tree.find(label_widget) else {
        return part.items.len();
    };
    part.items
        .iter()
        .position(|item| item.widget() == txt_id)
        .unwrap_or(part.items.len())
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §4.
pub fn draw_gather_progress_overlay(
    screen: &OpenScreen,
    progress_0_to_1: f32,
    label: &str,
    part: &mut DrawList,
) {
    if screen.hash != LEGACY_GATHER_PROGRESS_HASH {
        return;
    }
    let ratio = if progress_0_to_1.is_finite() {
        progress_0_to_1.clamp(0.0, 1.0)
    } else {
        0.0
    };
    draw_progress_overlay_for(
        screen,
        LEGACY_GATHER_PROGRESS_HASH,
        "TxtDiscrib",
        ratio,
        label,
        None,
        part,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_progress_overlay_for(
    screen: &OpenScreen,
    expected_hash: u32,
    label_widget: &str,
    ratio: f32,
    label: &str,
    tint_override: Option<[u8; 4]>,
    part: &mut DrawList,
) {
    if screen.hash != expected_hash {
        return;
    }
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }

    if let Some(bar_id) = screen.tree.find("ProgressBar") {
        if let Some(widget) = screen.tree.widget(bar_id) {
            if !widget.flags.contains(WidgetFlags::HIDDEN)
                && !widget.absolute.is_empty()
                && !widget.clip.is_empty()
            {
                let rect = widget.absolute;
                let fill_w = ((f64::from(rect.width) * f64::from(ratio)).round() as i32)
                    .clamp(0, rect.width);
                let mask_w = rect.width.saturating_sub(fill_w);
                if mask_w > 0 {
                    let dst =
                        RectI::new(rect.x.saturating_add(fill_w), rect.y, mask_w, rect.height);
                    let tint = tint_override.unwrap_or_else(|| {
                        let rgb = widget.props.get_color("ShadowColor").unwrap_or([0, 0, 0]);
                        let alpha = widget
                            .props
                            .get_i32("ShadowColorAlpha")
                            .map(|a| a.clamp(0, 255) as u8)
                            .unwrap_or(128);
                        [rgb[0], rgb[1], rgb[2], alpha]
                    });
                    let mut overlay = DrawList::default();
                    overlay.items.push(DrawItem::Quad(UiQuad {
                        widget: bar_id,
                        key: SpriteKey::SOLID,
                        dst,
                        tint,
                        scissor: widget.clip,
                        stretch: true,
                        src: None,
                    }));
                    overlay.stats.quads += 1;
                    let splice_idx = mask_splice_index(screen, label_widget, part);
                    splice_draw_list(part, splice_idx, overlay);
                }
            }
        }
    }

    if let Some(txt_id) = screen.tree.find(label_widget) {
        let mut removed_texts = 0usize;
        part.items.retain(|item| match item {
            DrawItem::Text(t) if t.widget == txt_id => {
                removed_texts += 1;
                false
            }
            _ => true,
        });
        part.stats.texts = part.stats.texts.saturating_sub(removed_texts);

        if !label.is_empty() {
            if let Some(widget) = screen.tree.widget(txt_id) {
                if !widget.flags.contains(WidgetFlags::HIDDEN)
                    && !widget.absolute.is_empty()
                    && !widget.clip.is_empty()
                {
                    let font = widget
                        .props
                        .get_i32("Font")
                        .map(|v| v.clamp(1, i32::from(u16::MAX)) as u16)
                        .unwrap_or(12);
                    let color = widget.props.get_color("Color").unwrap_or([255, 255, 255]);
                    let border = widget.props.get_color("BorderColor");
                    let h_align = widget
                        .props
                        .get_i32("HAlign")
                        .map(|v| v.clamp(0, 2) as u8)
                        .unwrap_or(1);
                    let v_align = widget
                        .props
                        .get_i32("VAlign")
                        .map(|v| v.clamp(0, 2) as u8)
                        .unwrap_or(1);
                    let multiline = widget.props.get_bool("MultiLine").unwrap_or(false);
                    let row_space = widget.props.get_i32("RowSpace").unwrap_or(0);
                    part.items.push(DrawItem::Text(UiTextCmd {
                        widget: txt_id,
                        text: Arc::from(label),
                        font,
                        color,
                        border,
                        rect: widget.absolute,
                        h_align,
                        v_align,
                        multiline,
                        row_space,
                        scissor: widget.clip,
                    }));
                    part.stats.texts += 1;
                }
            }
        }
    }
}

pub fn prepare_legacy_compose_progress_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_COMPOSE_PROGRESS_HASH;
    reparent_known_children(doc, "Main", &COMPOSE_PROGRESS_CHILD_SECTIONS);
}

pub fn prepare_legacy_notice_func_zone_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_NOTICE_FUNC_ZONE_HASH;
    let names: [&str; 4] = NOTICE_FUNC_ZONE_BUTTONS.map(|(n, _)| n);
    reparent_known_children(doc, "Main", &names);
}

pub fn bind_legacy_compose_progress_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_COMPOSE_PROGRESS_HASH {
        return;
    }
    if let Some(id) = screen.tree.find("txtLabel") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndText;
            w.flags.remove(WidgetFlags::DUMMY);
        }
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.insert(WidgetFlags::HIDDEN);
    }
}

pub fn bind_legacy_notice_func_zone_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_NOTICE_FUNC_ZONE_HASH {
        return;
    }
    for (btn, script) in NOTICE_FUNC_ZONE_BUTTONS {
        set_widget_button(screen, btn, Some(script));
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DISABLED | WidgetFlags::DUMMY);
                w.flags.insert(WidgetFlags::HIDDEN);
                w.flags.remove(WidgetFlags::INTERACTIVE);
            }
        }
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.insert(WidgetFlags::HIDDEN);
    }
}

fn format_compose_progress_label(cur: i32, max: i32, label: &str) -> String {
    let base = if label.trim().is_empty() {
        DEFAULT_COMPOSE_LABEL
    } else {
        label.trim()
    };
    let pct_int = (i64::from(cur) * 100 / i64::from(max.max(1))).clamp(0, 100);
    format!("{base}({pct_int}%)")
}

pub fn sync_compose_progress_hud(screen: &mut OpenScreen, progress: Option<(i32, i32, &str)>) {
    if screen.hash != LEGACY_COMPOSE_PROGRESS_HASH {
        return;
    }
    let active = progress.filter(|(cur, max, _)| *max > 0 && *cur > 0 && *cur <= *max);
    if let Some((cur, max, label)) = active {
        let formatted = format_compose_progress_label(cur, max, label);
        if let Some(id) = screen.tree.find("txtLabel") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("$Text", RawValue::text(formatted));
            }
        }
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.set(WidgetFlags::HIDDEN, active.is_none());
    }
}

pub fn draw_compose_progress_overlay(
    screen: &OpenScreen,
    cur: i32,
    max: i32,
    label: &str,
    part: &mut DrawList,
) {
    let ratio = (cur as f32 / max.max(1) as f32).clamp(0.0, 1.0);
    let formatted = format_compose_progress_label(cur, max, label);
    let tint = screen
        .tree
        .find("ProgressBar")
        .and_then(|id| screen.tree.widget(id))
        .map(|w| {
            let b = w.props.get_color("ShadowBeginColor").unwrap_or([0, 255, 0]);
            let e = w.props.get_color("ShadowEndColor").unwrap_or([255, 0, 0]);
            let a0 = w
                .props
                .get_i32("ShadowBeginColorAlpha")
                .or_else(|| w.props.get_i32("ShadowColorAlpha"))
                .map(|a| a.clamp(0, 255) as u8)
                .unwrap_or(128);
            let a1 = w
                .props
                .get_i32("ShadowEndColorAlpha")
                .or_else(|| w.props.get_i32("ShadowColorAlpha"))
                .map(|a| a.clamp(0, 255) as u8)
                .unwrap_or(128);
            let lerp = |u: u8, v: u8| {
                (f32::from(u) + (f32::from(v) - f32::from(u)) * ratio)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            [
                lerp(b[0], e[0]),
                lerp(b[1], e[1]),
                lerp(b[2], e[2]),
                lerp(a0, a1),
            ]
        });
    draw_progress_overlay_for(
        screen,
        LEGACY_COMPOSE_PROGRESS_HASH,
        "txtLabel",
        ratio,
        &formatted,
        tint,
        part,
    );
}

pub fn sync_notice_func_zone_hud(screen: &mut OpenScreen, map_id: u32) {
    if screen.hash != LEGACY_NOTICE_FUNC_ZONE_HASH {
        return;
    }
    // TODO(FEAT-15-29-02): render Btn3V3 mm:ss countdown from OperationRequest(0xc6) once R-06A resolves U-HUD-1.
    let active_btn: Option<&str> = match map_id {
        8000 | 6068 => Some("Btn3V3"),
        6074 => Some("BtnTongMelee"),
        6006 => Some("BtnTianMenZhen"),
        8907 => Some("BtnOneRoadBattle"),
        _ => None,
    };
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.set(WidgetFlags::HIDDEN, active_btn.is_none());
    }
    for (btn, _) in NOTICE_FUNC_ZONE_BUTTONS {
        let show = active_btn == Some(btn);
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, !show);
                w.flags.set(WidgetFlags::INTERACTIVE, show);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script_bridge::{classify_open_target, OpenTarget};
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader};

    #[test]
    fn interactive_bar_gather_targets_crafting_and_life_energy_sets_frames() {
        assert_eq!(classify_open_target("crafting"), OpenTarget::Crafting);
        assert_eq!(classify_open_target("trusteeship"), OpenTarget::Help);

        let mut doc = parse_layout(
            b"[UiConfig]\nIsShowCounter=1\n[WndMain]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=240\nHeight=40\n\
              [BtnEnergy]\n._WndType=WndButton\n._Parent=WndMain\nLeft=4\nTop=30\nWidth=135\nHeight=16\n\
              [ImgEnergyProcess]\n._WndType=WndImage\n._Parent=WndMain\nLeft=4\nTop=30\nWidth=135\nHeight=16\n",
            LEGACY_INTERACTIVE_BAR_HASH,
        );
        prepare_legacy_interactive_bar_layout(&mut doc);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_INTERACTIVE_BAR_HASH));
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_interactive_bar_widgets(screen, true);

        assert!(interactive_bar_show_counter(screen));
        let energy_id = screen.tree.find("ImgEnergyProcess").expect("energy");
        let btn_id = screen.tree.find("BtnEnergy").expect("BtnEnergy");
        assert!(screen
            .tree
            .widget(energy_id)
            .expect("widget")
            .flags
            .contains(WidgetFlags::HIDDEN));

        sync_interactive_bar_life_energy(screen, Some((50, 100, 0)), true, true);
        let w = screen.tree.widget(energy_id).expect("widget");
        assert!(!w.flags.contains(WidgetFlags::HIDDEN));
        assert!(!screen
            .tree
            .widget(btn_id)
            .expect("widget")
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert_eq!(w.props.get_i32("Frame"), Some(8));
        assert_eq!(w.props.get_text("_EnergyLabel").as_deref(), Some("50/100"));
    }
}
