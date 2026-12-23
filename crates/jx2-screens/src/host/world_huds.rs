use std::collections::HashMap;
use std::sync::Arc;

use crate::minimap::{hide_widget, set_widget_button, splice_draw_list};
use jx2_app::GameSession;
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
    sync_interactive_bar_energy(screen, 100);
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

/// Computes the player stamina/energy percentage (`0..=100`) from [`GameSession`] vitals.
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): call sync_interactive_bar_energy_from_session from host.rs on vitals sync.
#[must_use]
pub fn energy_pct_from_session(session: &GameSession) -> u8 {
    let Some(vitals) = session.local_vitals() else {
        return 100;
    };
    let Some(max_stamina) = vitals.max_stamina else {
        return 100;
    };
    if max_stamina <= 0 {
        return 0;
    }
    let stamina = i32::from(vitals.stamina.unwrap_or(0)).max(0);
    ((stamina * 100) / i32::from(max_stamina)).clamp(0, 100) as u8
}

/// Syncs `ImgEnergyProcess` width, clip, and tooltip on `KUiInteractiveBar` from live player stamina.
#[allow(dead_code)] // TODO(FEAT-23-STAGE2): call sync_interactive_bar_energy_from_session from host.rs on vitals sync.
pub fn sync_interactive_bar_energy_from_session(screen: &mut OpenScreen, session: &GameSession) {
    sync_interactive_bar_energy(screen, energy_pct_from_session(session));
}

/// Syncs `ImgEnergyProcess` width/clip and progress metadata (`0..=100`%) on `KUiInteractiveBar`.
pub fn sync_interactive_bar_energy(screen: &mut OpenScreen, energy_pct: u8) {
    if screen.hash != LEGACY_INTERACTIVE_BAR_HASH {
        return;
    }
    let clamped = energy_pct.min(100);
    let mut updated = false;
    if let Some(id) = screen.tree.find("ImgEnergyProcess") {
        if let Some(w) = screen.tree.widget_mut(id) {
            let base_width = w
                .props
                .get_i32("_BaseWidth")
                .unwrap_or(w.local.width)
                .max(0);
            w.props
                .insert("_BaseWidth", RawValue::text(base_width.to_string()));
            let fill_w = ((base_width * i32::from(clamped)) + 50) / 100;
            w.local.width = fill_w.clamp(0, base_width);
            w.props
                .insert("ProcessValue", RawValue::text(clamped.to_string()));
            w.props
                .insert("$Tip", RawValue::text(format!("Hoạt lực: {clamped}%")));
            updated = true;
        }
    }
    if updated {
        screen.tree.reflow();
        if let Some(id) = screen.tree.find("ImgEnergyProcess") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.clip = w.clip.intersect(&w.absolute);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script_bridge::{classify_open_target, OpenTarget};
    use jx2_protocol::{ProtocolDispatcher, S2cPlayerNormalSync, S2cSyncWorld, ServerPacket};
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader};
    use jx2_vfs::{FindFileMode, VirtualFileSystem};
    use jx2_world::WorldSimulation;

    #[test]
    fn interactive_bar_gather_targets_crafting_and_energy_updates_width_and_clip() {
        assert_eq!(classify_open_target("crafting"), OpenTarget::Crafting);
        assert_eq!(classify_open_target("trusteeship"), OpenTarget::Help);

        let mut doc = parse_layout(
            b"[WndMain]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=240\nHeight=40\n\
              [ImgEnergyProcess]\n._WndType=WndImage\n._Parent=WndMain\nLeft=4\nTop=30\nWidth=200\nHeight=6\n",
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

        sync_interactive_bar_energy(screen, 50);
        let energy_id = screen.tree.find("ImgEnergyProcess").expect("energy");
        let w = screen.tree.widget(energy_id).expect("widget");
        assert_eq!(w.local.width, 100);
        assert_eq!(w.clip.width, 100);
        assert_eq!(w.props.get_text("ProcessValue").as_deref(), Some("50"));

        let client_path = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
        let vfs = Arc::new(VirtualFileSystem::new(
            if client_path.exists() {
                client_path
            } else {
                std::path::Path::new(".")
            },
            FindFileMode::DiskFirst,
        ));
        if let Ok(sim) = WorldSimulation::new(vfs) {
            let mut session = GameSession::new(sim);
            let mut dispatcher = ProtocolDispatcher::new();
            let sync = dispatcher
                .encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
                    subworld_id: 1,
                    region_id: 0,
                    weather: 0,
                    reserved: [0; 4],
                }))
                .unwrap();
            let _ = session.feed_network_frame(&sync);
            let player = dispatcher
                .encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
                    S2cPlayerNormalSync {
                        player_id: 1,
                        sex: 1,
                        figure: 0,
                        level: 10,
                        camp: 0,
                        raw_0b: 0,
                        aux_0c: 0,
                        exp_low: 0,
                        exp_high: 0,
                        stat_15: 0,
                        stat_17: 0,
                        stat_19: 0,
                        stat_1b: 0,
                        stat_1d: 0,
                        field_1f: 100,
                        life: 100,
                        field_27: 100,
                        mana: 100,
                        field_2f: 200,
                        attr_11_raw: 50,
                        field_33: 0,
                        map_x: 0,
                        map_y: 0,
                        state_flags: 0,
                        bag_silver: 0,
                        storage_silver: 0,
                        tong_name: String::new(),
                        tong_title: String::new(),
                        tong_field: 0,
                        tong_flag: 0,
                        stall_name: String::new(),
                        name: "Tester".into(),
                        secondary_name: String::new(),
                        feature_flags: 0,
                        anti_addiction: Default::default(),
                        stat_101: 0,
                        stat_105: 0,
                        stat_109: 0,
                        player_word_ee: 0,
                        stat_f9: 0,
                        stat_fd: 0,
                        tong_name_id: 0,
                    },
                )))
                .unwrap();
            let _ = session.feed_network_frame(&player);
            sync_interactive_bar_energy_from_session(screen, &session);
            let w = screen.tree.widget(energy_id).expect("widget");
            assert_eq!(w.props.get_text("ProcessValue").as_deref(), Some("25"));
            assert_eq!(w.local.width, 50);
            assert_eq!(w.clip.width, 50);
        }
    }
}
