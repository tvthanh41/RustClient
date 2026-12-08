use std::collections::HashMap;
use std::sync::Arc;

use crate::minimap::{hide_widget, splice_draw_list};
use jx2_app::GameSession;
use jx2_ui::{
    DrawItem, DrawList, LayoutDoc, OpenScreen, RawValue, RectI, SpriteKey, UiQuad, WidgetFlags,
    WidgetId, WndClass,
};

pub const LEGACY_ROLE_STATUS_HASH: u32 = 0x9621_1aae;

const STRIPPED_SECTIONS: [&str; 3] = ["BtnRank_01", "BtnRank_02", "BtnRank_03"];

const HIDDEN_SECTIONS: [&str; 9] = [
    "LifeOuterWoundTxt",
    "LifeInnerWoundTxt",
    "txtStatusLeftTime",
    "txtStatusLeftTime1",
    "HealthExp",
    "CustomStatePic",
    "CustomStateDesc",
    "StatusPicOffset",
    "VirtualWnd",
];

const VITAL_TEXT_WIDGETS: [&str; 4] = ["LifeTxt", "ManaTxt", "StaminaTxt", "ExpTxt"];

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §3.
pub fn prepare_legacy_role_status_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_ROLE_STATUS_HASH;
    doc.sections.retain(|sec| {
        !STRIPPED_SECTIONS
            .iter()
            .any(|name| sec.name.eq_ignore_ascii_case(name))
    });

    for sec in &mut doc.sections {
        let normalized = sec.parent.as_deref().and_then(|parent| {
            let trimmed = parent.trim();
            (trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2)
                .then(|| trimmed[1..trimmed.len() - 1].trim().to_owned())
        });
        if let Some(normalized) = normalized {
            sec.parent = Some(Arc::from(normalized.as_str()));
            sec.explicit
                .insert("._Parent", RawValue::text(normalized.clone()));
            if let Some(resolved) = sec.resolved.as_mut() {
                resolved.insert("._Parent", RawValue::text(normalized));
            }
        }
    }

    relink_layout_parents(doc);
}

fn relink_layout_parents(doc: &mut LayoutDoc) {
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

    if let Some(main_idx) = doc.index_of("Main") {
        if doc.sections[main_idx].parent_index.is_none() {
            for idx in 0..count {
                if idx == main_idx || doc.sections[idx].parent_index.is_some() {
                    continue;
                }
                doc.sections[idx].parent_index = Some(main_idx);
                doc.sections[idx].implicit_parent = true;
            }
        }
    }

    doc.root = doc.index_of("Main").or_else(|| doc.roots().next());
}

fn set_widget_text(screen: &mut OpenScreen, name: &str, text: &str) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("$Text", RawValue::text(text));
        }
    }
}

fn set_widget_label(screen: &mut OpenScreen, name: &str, label: &str) {
    if let Some(id) = screen.tree.find(name) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("$Label", RawValue::text(label));
        }
    }
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §3.
pub fn bind_legacy_role_status_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_ROLE_STATUS_HASH {
        return;
    }

    let img18_ids: Vec<WidgetId> = screen
        .tree
        .arena()
        .iter()
        .filter(|w| w.name.eq_ignore_ascii_case("Img18"))
        .map(|w| w.id)
        .collect();
    for id in img18_ids {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("Image", RawValue::text(""));
            w.flags.insert(WidgetFlags::HIDDEN);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }

    let prefix_hidden_ids: Vec<WidgetId> = screen
        .tree
        .arena()
        .iter()
        .filter(|w| {
            let lower = w.name.to_ascii_lowercase();
            lower.starts_with("statuspic") || lower.starts_with("txtstatuslefttime")
        })
        .map(|w| w.id)
        .collect();
    for id in prefix_hidden_ids {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::HIDDEN);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }

    for name in HIDDEN_SECTIONS {
        hide_widget(screen, name);
    }

    for name in VITAL_TEXT_WIDGETS {
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndText;
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
    }

    // TODO(FEAT-22-15A): wire player rank once synced
    set_widget_label(screen, "BtnRank", "0");
}

pub fn sync_role_status_hud(screen: &mut OpenScreen, session: &GameSession) {
    if screen.hash != LEGACY_ROLE_STATUS_HASH {
        return;
    }

    let vitals = session.local_vitals().unwrap_or_default();
    let hp = vitals.life.unwrap_or(0).max(0);
    let max_hp = vitals.max_life.unwrap_or(0).max(0);
    let mp = vitals.mana.unwrap_or(0).max(0);
    let max_mp = vitals.max_mana.unwrap_or(0).max(0);
    let sta = i32::from(vitals.stamina.unwrap_or(0)).max(0);
    let max_sta = i32::from(vitals.max_stamina.unwrap_or(0)).max(0);

    set_widget_text(screen, "LifeTxt", &format!("{hp}/{max_hp}"));
    set_widget_text(screen, "ManaTxt", &format!("{mp}/{max_mp}"));
    set_widget_text(screen, "StaminaTxt", &format!("{sta}/{max_sta}"));

    let (level, exp) = session.local_experience().unwrap_or((0, 0));
    set_widget_label(screen, "BtnLevel", &level.to_string());
    // TODO(FEAT-22-15A): wire next_level_exp table for %
    set_widget_text(screen, "ExpTxt", &exp.to_string());
    set_widget_label(screen, "Ico-Exp", "0%");
}

fn fill_ratio(cur: i32, max: i32) -> f32 {
    if max <= 0 {
        return 0.0;
    }
    (f64::from(cur.max(0)) / f64::from(max)).clamp(0.0, 1.0) as f32
}

fn bar_mask_splice_index(screen: &OpenScreen, part: &DrawList) -> usize {
    let item_widget = |item: &DrawItem| match item {
        DrawItem::Quad(q) => q.widget,
        DrawItem::Text(t) => t.widget,
    };

    let after_main = part
        .items
        .iter()
        .rposition(|item| item_widget(item) == screen.root)
        .map(|idx| idx + 1);

    let text_targets = [
        screen.tree.find("LifeTxt"),
        screen.tree.find("ManaTxt"),
        screen.tree.find("StaminaTxt"),
        screen.tree.find("ExpTxt"),
        screen.tree.find("Ico-Exp"),
    ];
    let before_text = part.items.iter().position(|item| {
        let wid = item_widget(item);
        text_targets.iter().flatten().any(|&target| target == wid)
    });

    match (after_main, before_text) {
        (Some(bg), Some(txt)) => bg.min(txt),
        (Some(bg), None) => bg,
        (None, Some(txt)) => txt,
        (None, None) => part.items.len(),
    }
}

pub fn draw_legacy_role_status_overlay(
    screen: &OpenScreen,
    session: &GameSession,
    part: &mut DrawList,
) {
    if screen.hash != LEGACY_ROLE_STATUS_HASH {
        return;
    }
    if screen
        .tree
        .widget(screen.root)
        .is_some_and(|w| w.flags.contains(WidgetFlags::HIDDEN))
    {
        return;
    }

    let vitals = session.local_vitals().unwrap_or_default();
    let bars = [
        (
            "Life",
            fill_ratio(vitals.life.unwrap_or(0), vitals.max_life.unwrap_or(0)),
        ),
        (
            "Mana",
            fill_ratio(vitals.mana.unwrap_or(0), vitals.max_mana.unwrap_or(0)),
        ),
        (
            "Sta",
            fill_ratio(
                i32::from(vitals.stamina.unwrap_or(0)),
                i32::from(vitals.max_stamina.unwrap_or(0)),
            ),
        ),
        // TODO(FEAT-22-15A): wire next_level_exp table for %
        ("Exp", 0.0_f32),
    ];

    let mut overlay = DrawList::default();
    for (bar_name, ratio) in bars {
        let Some(bar_id) = screen.tree.find(bar_name) else {
            continue;
        };
        let Some(widget) = screen.tree.widget(bar_id) else {
            continue;
        };
        if widget.flags.contains(WidgetFlags::HIDDEN)
            || widget.absolute.is_empty()
            || widget.clip.is_empty()
        {
            continue;
        }
        let rect = widget.absolute;
        let fill_w =
            ((f64::from(rect.width) * f64::from(ratio)).round() as i32).clamp(0, rect.width);
        let mask_w = rect.width.saturating_sub(fill_w);
        if mask_w <= 0 {
            continue;
        }
        let dst = RectI::new(rect.x.saturating_add(fill_w), rect.y, mask_w, rect.height);
        let rgb = widget.props.get_color("ShadowColor").unwrap_or([0, 0, 0]);
        let alpha = widget
            .props
            .get_i32("ShadowColorAlpha")
            .map(|a| a.clamp(0, 255) as u8)
            .unwrap_or(128);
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
    }

    if !overlay.is_empty() {
        let splice_idx = bar_mask_splice_index(screen, part);
        splice_draw_list(part, splice_idx, overlay);
    }
}
