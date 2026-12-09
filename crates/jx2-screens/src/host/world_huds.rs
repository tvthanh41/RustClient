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
pub const SCRIPT_INTERACTIVE_STALL: &str = "InteractiveBarStall()";
pub const SCRIPT_INTERACTIVE_WHISPER: &str = "InteractiveBarWhisper()";

const DEFAULT_REALM_TITLE: &str = "VLTK2";
const SYSTEM_STATUS_CHILD_SECTIONS: [&str; 1] = ["txtGameTitle"];
const GATHER_PROGRESS_CHILD_SECTIONS: [&str; 2] = ["ProgressBar", "TxtDiscrib"];
const INTERACTIVE_BAR_REPARENT_SECTIONS: [&str; 2] = ["BntJiaoHu", "ImgEnergyProcess"];
const INTERACTIVE_BAR_STRIPPED_SECTIONS: [&str; 2] = ["UiConfig", "test"];
const INTERACTIVE_BAR_ACTION_BUTTONS: [&str; 10] = [
    "BntJiaoHu1",
    "BntJiaoHu2",
    "BntJiaoHu3",
    "BntJiaoHu4",
    "BntJiaoHu5",
    "BntJiaoHu6",
    "BntJiaoHu7",
    "BntJiaoHu8",
    "BntJiaoHu9",
    "BntJiaoHu10",
];
const INTERACTIVE_BAR_BOUND_BUTTONS: [(&str, &str); 4] = [
    ("BntJiaoHu1", SCRIPT_INTERACTIVE_TRADE),
    ("BntJiaoHu2", SCRIPT_INTERACTIVE_PARTY),
    ("BntJiaoHu4", SCRIPT_INTERACTIVE_STALL),
    ("BntJiaoHu7", SCRIPT_INTERACTIVE_WHISPER),
];
// TODO(FEAT-22-17B): Friend/ViewEquip/Follow/Battlefield/Help handlers not yet in ScreenHost
const INTERACTIVE_BAR_DISABLED_BUTTONS: [&str; 5] = [
    "BntJiaoHu3",
    "BntJiaoHu5",
    "BntJiaoHu6",
    "BntJiaoHu9",
    "BntJiaoHu10",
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
    // TODO(FEAT-22-17A): show when GameSession exposes gather/cast progress timer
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
    if let Some(bar_id) = screen.tree.find("BntJiaoHu") {
        if let Some(bar) = screen.tree.widget_mut(bar_id) {
            if bar.flags.contains(WidgetFlags::DUMMY) {
                bar.flags.remove(WidgetFlags::DUMMY);
                bar.flags.insert(WidgetFlags::PENETRABLE);
            }
        }
    }
    for meta in INTERACTIVE_BAR_STRIPPED_SECTIONS {
        hide_widget(screen, meta);
    }
    set_interactive_bar_toggle_button(screen, "BtnUnexpand", SCRIPT_INTERACTIVE_UNEXPAND, expanded);
    set_interactive_bar_toggle_button(screen, "BtnExpand", SCRIPT_INTERACTIVE_EXPAND, !expanded);

    for btn in INTERACTIVE_BAR_ACTION_BUTTONS {
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, !expanded);
            }
        }
    }
    for (btn, script) in INTERACTIVE_BAR_BOUND_BUTTONS {
        set_widget_button(screen, btn, Some(script));
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DISABLED);
                w.flags.set(WidgetFlags::HIDDEN, !expanded);
                w.flags.set(WidgetFlags::INTERACTIVE, expanded);
            }
        }
    }
    // TODO(FEAT-22-17B): Friend/ViewEquip/Follow/Battlefield/Help handlers not yet in ScreenHost
    for btn in INTERACTIVE_BAR_DISABLED_BUTTONS {
        if let Some(id) = screen.tree.find(btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.insert(WidgetFlags::DISABLED);
                w.flags.remove(WidgetFlags::INTERACTIVE);
                w.flags.set(WidgetFlags::HIDDEN, !expanded);
            }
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
