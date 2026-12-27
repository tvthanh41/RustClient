use std::collections::HashMap;
use std::sync::Arc;

use crate::minimap::{hide_widget, set_widget_button, splice_draw_list};
use jx2_ui::{
    DrawItem, DrawList, LayoutDoc, OpenScreen, RawValue, RectI, SpriteKey, UiQuad, UiTextCmd,
    WidgetFlags, WndClass,
};

pub const LEGACY_SYSTEM_STATUS_HASH: u32 = 0x3c92_c2b5;
pub const LEGACY_GATHER_PROGRESS_HASH: u32 = 0xcef6_b2cb;
pub const LEGACY_INTERACTIVE_BAR_HASH: u32 = 0xf9a4_d907;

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

fn find_section_ci(doc: &LayoutDoc, name: &str) -> Option<usize> {
    doc.sections
        .iter()
        .position(|sec| sec.name.eq_ignore_ascii_case(name))
}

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

fn gather_mask_splice_index(screen: &OpenScreen, part: &DrawList) -> usize {
    let Some(txt_id) = screen.tree.find("TxtDiscrib") else {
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
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }

    let ratio = if progress_0_to_1.is_finite() {
        progress_0_to_1.clamp(0.0, 1.0)
    } else {
        0.0
    };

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
                    let rgb = widget.props.get_color("ShadowColor").unwrap_or([0, 0, 0]);
                    let alpha = widget
                        .props
                        .get_i32("ShadowColorAlpha")
                        .map(|a| a.clamp(0, 255) as u8)
                        .unwrap_or(128);
                    let mut overlay = DrawList::default();
                    overlay.items.push(DrawItem::Quad(UiQuad {
                        widget: bar_id,
                        key: SpriteKey::SOLID,
                        dst,
                        tint: [rgb[0], rgb[1], rgb[2], alpha],
                        scissor: widget.clip,
                        stretch: true,
                        src: None,
                    }));
                    overlay.stats.quads += 1;
                    let splice_idx = gather_mask_splice_index(screen, part);
                    splice_draw_list(part, splice_idx, overlay);
                }
            }
        }
    }

    if let Some(txt_id) = screen.tree.find("TxtDiscrib") {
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
