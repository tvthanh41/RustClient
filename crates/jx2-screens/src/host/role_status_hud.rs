use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use crate::minimap::{hide_widget, set_widget_prop_text_if_changed, splice_draw_list, StackStr};
use jx2_app::GameSession;
use jx2_protocol::CombatStatusPayload;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    draw_item_tooltip_lines, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI,
    RawValue, RectI, SpriteKey, TooltipLine, UiQuad, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};
use jx2_world::LocalStatusDescriptor;

pub const LEGACY_ROLE_STATUS_HASH: u32 = 0x9621_1aae;
pub const SCRIPT_ROLE_STATUS_RANK: &str = "Open([[rank]])";
pub const SCRIPT_ROLE_STATUS_TOGGLE_TEXT: &str = "RoleStatusToggleBarText()";
pub const ROLE_STATUS_TOOLTIP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 17);
const LOW_VITAL_BLINK_RATIO: f32 = 0.20;

const STRIPPED_SECTIONS: [&str; 3] = ["BtnRank_01", "BtnRank_02", "BtnRank_03"];

const HIDDEN_SECTIONS: [&str; 8] = [
    "LifeOuterWoundTxt",
    "LifeInnerWoundTxt",
    "txtStatusLeftTime",
    "txtStatusLeftTime1",
    "HealthExp",
    "CustomStatePic",
    "CustomStateDesc",
    "StatusPicOffset",
];

const VITAL_TEXT_WIDGETS: [&str; 4] = ["LifeTxt", "ManaTxt", "StaminaTxt", "ExpTxt"];
const MAX_STATUS_SLOTS: usize = 20;
const MAX_DIRECT_STATUS_ID: u16 = 153;
const CUSTOM_STATUS_ID_MIN: u16 = 154;
const CUSTOM_STATUS_ID_MAX: u16 = 163;
const MAX_CUSTOM_STATE_IMAGES: usize = 8;
const DEFAULT_STATUS_OFFSET: (i32, i32) = (290, -48);
const DEFAULT_STATUS_ICON_SIZE: i32 = 20;

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §3.
#[must_use]
pub fn format_status_remaining_time(sec: i32) -> String {
    if sec < 0 {
        return "N/A".to_owned();
    }
    let hours = sec / 3600;
    if hours > 0 {
        return format!(" {hours}h");
    }
    let mins = (sec % 3600) / 60;
    if mins > 10 {
        return format!(" {mins}m");
    }
    format!("{mins}:{:02}", sec % 60)
}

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

    if let Some(sec) = doc
        .sections
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case("BtnRank"))
    {
        // Legacy LoadScheme shifts BtnRank X by (screen_w - 800). See docs/evidence/world-entry-huds-and-status-bar-parity.md.
        for bag in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
            bag.insert("AutoAglin", RawValue::text("1"));
            bag.insert("XAglinType", RawValue::text("1"));
            bag.insert("YAglinType", RawValue::text("0"));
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
    set_widget_prop_text_if_changed(screen, name, "$Text", text);
}

fn set_widget_label(screen: &mut OpenScreen, name: &str, label: &str) {
    set_widget_prop_text_if_changed(screen, name, "$Label", label);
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

    if let Some(root) = screen.tree.widget_mut(screen.root) {
        if root.flags.contains(WidgetFlags::DUMMY) {
            root.flags.remove(WidgetFlags::DUMMY);
            root.flags.insert(WidgetFlags::PENETRABLE);
        }
    }
    if let Some(id) = screen.tree.find("BtnRank") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.insert(WidgetFlags::INTERACTIVE);
            w.flags.remove(WidgetFlags::DUMMY | WidgetFlags::DISABLED);
            w.props
                .insert("Script", RawValue::text(SCRIPT_ROLE_STATUS_RANK));
        }
    }
    if let Some(w) = screen
        .tree
        .find("VirtualWnd")
        .and_then(|id| screen.tree.widget_mut(id))
    {
        w.class = WndClass::WndButton;
        w.flags
            .remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY | WidgetFlags::DISABLED);
        w.flags.insert(WidgetFlags::INTERACTIVE);
        w.props
            .insert("Script", RawValue::text(SCRIPT_ROLE_STATUS_TOGGLE_TEXT));
    }
    set_widget_label(screen, "BtnRank", "?");
}

pub fn sync_role_status_hud(screen: &mut OpenScreen, session: &GameSession, blink_on: bool) {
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

    let mut buf = StackStr::<48>::new();
    let _ = write!(buf, "{hp}/{max_hp}");
    set_widget_text(screen, "LifeTxt", buf.as_str());

    buf.clear();
    let _ = write!(buf, "{mp}/{max_mp}");
    set_widget_text(screen, "ManaTxt", buf.as_str());

    buf.clear();
    let _ = write!(buf, "{sta}/{max_sta}");
    set_widget_text(screen, "StaminaTxt", buf.as_str());

    let rank = local_player_rank(session);
    if rank > 0 {
        buf.clear();
        let _ = write!(buf, "{rank}");
        set_widget_label(screen, "BtnRank", buf.as_str());
    } else {
        set_widget_label(screen, "BtnRank", "?");
    }

    let (level, exp) = session.local_experience().unwrap_or((0, 0));
    buf.clear();
    let _ = write!(buf, "{level}");
    set_widget_label(screen, "BtnLevel", buf.as_str());

    let (banked_levels, exp_pct, _, _) = compute_banked_exp_progress(session);
    buf.clear();
    let _ = write!(buf, "{exp}({exp_pct:.2}%)");
    set_widget_text(screen, "ExpTxt", buf.as_str());
    buf.clear();
    let _ = write!(buf, "{banked_levels}");
    set_widget_label(screen, "Ico-Exp", buf.as_str());

    let mut layout_dirty = false;
    for (bar_name, ico_name, ratio) in [
        ("Life", "Ico-Life", fill_ratio(hp, max_hp)),
        ("Mana", "Ico-Mana", fill_ratio(mp, max_mp)),
        ("Sta", "Ico-Sta", fill_ratio(sta, max_sta)),
    ] {
        let Some(bar_id) = screen.tree.find(bar_name) else {
            continue;
        };
        let Some(ico_id) = screen.tree.find(ico_name) else {
            continue;
        };
        let Some(bar) = screen.tree.widget(bar_id) else {
            continue;
        };
        let (bar_x, bar_w) = (bar.local.x, bar.local.width);
        let fill_edge = (f64::from(bar_w) * f64::from(ratio)).floor() as i32;
        if let Some(ico) = screen.tree.widget_mut(ico_id) {
            let base_x = if ico.parent == Some(bar_id) { 0 } else { bar_x };
            let new_x = base_x + fill_edge - ico.local.width / 2;
            if ico.local.x != new_x {
                ico.local.x = new_x;
                layout_dirty = true;
            }
        }
        let frame = if ratio <= LOW_VITAL_BLINK_RATIO && blink_on {
            "1"
        } else {
            "0"
        };
        set_widget_prop_text_if_changed(screen, ico_name, "Frame", frame);
    }
    if layout_dirty {
        screen.tree.reflow();
    }
}

pub fn sync_role_status_bar_text_visibility(screen: &mut OpenScreen, show_bar_text: bool) {
    if screen.hash != LEGACY_ROLE_STATUS_HASH {
        return;
    }
    for name in VITAL_TEXT_WIDGETS {
        if let Some(w) = screen
            .tree
            .find(name)
            .and_then(|id| screen.tree.widget_mut(id))
        {
            w.flags.set(WidgetFlags::HIDDEN, !show_bar_text);
        }
    }
}

#[must_use]
pub fn format_status_tooltip_duration(sec: i32) -> String {
    if sec < 0 {
        return " còn: N/A giây".to_owned();
    }
    let (hours, mins, secs) = (sec / 3600, (sec % 3600) / 60, sec % 60);
    if hours > 0 {
        format!("Còn lại: {hours} giờ {mins} phút {secs} giây")
    } else if mins > 0 {
        format!("Còn lại: {mins} phút {secs} giây")
    } else {
        format!(" còn: {secs} giây")
    }
}

fn resolve_status_tooltip_name(screen: &OpenScreen, status: &LocalStatusDescriptor) -> String {
    if let Some(t) = status
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return t.to_owned();
    }
    if status.status_id <= MAX_DIRECT_STATUS_ID {
        let name = format!("StatusPic{}", status.status_id);
        if let Some(s) = screen
            .tree
            .find(&name)
            .and_then(|id| screen.tree.widget(id))
            .and_then(|w| w.props.get_text("$").or_else(|| w.props.get_text("$Tip")))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
        {
            return s;
        }
    } else if (CUSTOM_STATUS_ID_MIN..=CUSTOM_STATUS_ID_MAX).contains(&status.status_id) {
        let key = format!("Desc_{}", status.status_id - CUSTOM_STATUS_ID_MIN);
        if let Some(s) = screen
            .tree
            .find("CustomStateDesc")
            .and_then(|id| screen.tree.widget(id))
            .and_then(|w| w.props.get_text(&key))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
        {
            return s;
        }
    }
    if let CombatStatusPayload::Tail { bytes, .. } = status.payload {
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        let text = String::from_utf8_lossy(&bytes[..end]).trim().to_owned();
        if !text.is_empty() {
            return text;
        }
    }
    format!("Status {}", status.status_id)
}

fn bar_tooltip_label(
    screen: &OpenScreen,
    bar_name: &str,
    txt_name: &str,
    fallback: &str,
) -> String {
    let get = |n: &str| {
        screen
            .tree
            .find(n)
            .and_then(|id| screen.tree.widget(id))
            .and_then(|w| {
                w.props
                    .get_text("$Tip")
                    .or_else(|| w.props.get_text("$Label"))
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
            })
    };
    get(bar_name)
        .or_else(|| get(txt_name))
        .or_else(|| (bar_name == "Exp").then(|| get("HealthExp")).flatten())
        .unwrap_or_else(|| fallback.to_owned())
}

#[must_use]
pub fn resolve_role_status_hover_tooltip(
    screen: &OpenScreen,
    session: &GameSession,
    local_statuses: &[LocalStatusDescriptor],
    cursor: PointI,
    show_bar_text: bool,
) -> Option<Vec<TooltipLine>> {
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let ((rx, ry), (ox, oy)) = (
        (root.absolute.x, root.absolute.y),
        status_pic_offset(screen),
    );
    for (slot_idx, status) in local_statuses.iter().take(MAX_STATUS_SLOTS).enumerate() {
        if resolve_status_sprite_key(screen, status.status_id).is_none() {
            continue;
        }
        let Some((_, slot)) = status_slot_rect(screen, slot_idx) else {
            continue;
        };
        let rect = RectI::new(
            rx.saturating_add(slot.x).saturating_add(ox),
            ry.saturating_add(slot.y).saturating_add(oy),
            slot.width,
            slot.height,
        );
        if rect.contains(cursor) {
            return Some(vec![
                TooltipLine::solid(resolve_status_tooltip_name(screen, status), [255, 255, 255]),
                TooltipLine::solid(
                    format_status_tooltip_duration(status.remaining_seconds),
                    [255, 224, 96],
                ),
            ]);
        }
    }
    let v = session.local_vitals().unwrap_or_default();
    let bars = [
        (
            "Life",
            "LifeTxt",
            "Sinh lực",
            Some((v.life.unwrap_or(0).max(0), v.max_life.unwrap_or(0).max(0))),
        ),
        (
            "Mana",
            "ManaTxt",
            "Nội lực",
            Some((v.mana.unwrap_or(0).max(0), v.max_mana.unwrap_or(0).max(0))),
        ),
        (
            "Sta",
            "StaminaTxt",
            "Thể lực",
            Some((
                i32::from(v.stamina.unwrap_or(0)).max(0),
                i32::from(v.max_stamina.unwrap_or(0)).max(0),
            )),
        ),
        ("Exp", "ExpTxt", "Kinh nghiệm", None),
    ];
    for (bar, txt, fallback, vals) in bars {
        let Some(w) = screen.tree.find(bar).and_then(|id| screen.tree.widget(id)) else {
            continue;
        };
        if w.flags.contains(WidgetFlags::HIDDEN) || !w.absolute.contains(cursor) {
            continue;
        }
        let label = bar_tooltip_label(screen, bar, txt, fallback);
        let line = match vals {
            Some((cur, max)) if !show_bar_text => format!("{label} {cur}/{max}"),
            Some(_) => label,
            None => {
                let (_, exp) = session.local_experience().unwrap_or((0, 0));
                let (_, pct, _, next) = compute_banked_exp_progress(session);
                format!("{label} {exp}({pct:.2}%)/{next}")
            }
        };
        return Some(vec![TooltipLine::solid(line, [255, 255, 255])]);
    }
    None
}

pub fn draw_role_status_tooltip_overlay(
    shell: &DawnUiShell,
    session: &GameSession,
    local_statuses: &[LocalStatusDescriptor],
    show_bar_text: bool,
    cursor: PointI,
    metrics: &dyn TextMetrics,
    list: &mut DrawList,
) {
    if shell.has_modal() {
        return;
    }
    let Some(screen) = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
    else {
        return;
    };
    if !shell.accepts_input(screen.id) {
        return;
    }
    if let Some(lines) =
        resolve_role_status_hover_tooltip(screen, session, local_statuses, cursor, show_bar_text)
    {
        let _ = draw_item_tooltip_lines(
            list,
            ROLE_STATUS_TOOLTIP_DRAW_TAG,
            cursor,
            shell.viewport(),
            &lines,
            [180, 156, 72, 255],
            metrics,
        );
    }
}

fn local_player_rank(session: &GameSession) -> i32 {
    session
        .sim
        .world
        .local_player
        .and_then(|key| session.sim.world.get(key))
        .map_or(0, |e| {
            i32::from(e.player_normal_sync_mirror.player_word_ee as i16)
        })
}

// Iterative banked level-up count and remainder ratio. See docs/evidence/world-entry-huds-and-status-bar-parity.md.
#[must_use]
pub fn compute_banked_exp_progress(session: &GameSession) -> (u32, f64, f32, i64) {
    let Some(entity) = session
        .sim
        .world
        .local_player
        .and_then(|key| session.sim.world.get(key))
    else {
        return (0, 0.0, 0.0, 0);
    };
    let mut rem_exp = entity.player_normal_sync_mirror.experience;
    let mut cur_level = entity.level;
    let reborn_hi = entity.reborn_hi;
    let mut banked_levels: u32 = 0;
    let mut cur_next = session
        .sim
        .world
        .level_exp
        .next_level_exp(cur_level, reborn_hi)
        .filter(|&n| n > 0)
        .unwrap_or(0);
    while cur_next > 0 && rem_exp >= cur_next as u64 {
        rem_exp -= cur_next as u64;
        banked_levels = banked_levels.saturating_add(1);
        cur_level = cur_level.saturating_add(1);
        cur_next = session
            .sim
            .world
            .level_exp
            .next_level_exp(cur_level, reborn_hi)
            .filter(|&n| n > 0)
            .unwrap_or(0);
    }
    if cur_next <= 0 {
        return (banked_levels, 0.0, 0.0, 0);
    }
    let ratio = (rem_exp as f64 / cur_next as f64).clamp(0.0, 1.0);
    (banked_levels, ratio * 100.0, ratio as f32, cur_next)
}

fn fill_ratio(cur: i32, max: i32) -> f32 {
    if max <= 0 {
        return 0.0;
    }
    (f64::from(cur.max(0)) / f64::from(max)).clamp(0.0, 1.0) as f32
}

fn bar_mask_splice_index(screen: &OpenScreen, part: &DrawList) -> usize {
    let item_widget = |item: &DrawItem| item.widget();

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

fn status_pic_offset(screen: &OpenScreen) -> (i32, i32) {
    let Some(id) = screen.tree.find("StatusPicOffset") else {
        return DEFAULT_STATUS_OFFSET;
    };
    let Some(widget) = screen.tree.widget(id) else {
        return DEFAULT_STATUS_OFFSET;
    };
    (
        widget.props.get_i32("X").unwrap_or(DEFAULT_STATUS_OFFSET.0),
        widget.props.get_i32("Y").unwrap_or(DEFAULT_STATUS_OFFSET.1),
    )
}

fn status_slot_rect(screen: &OpenScreen, slot_index: usize) -> Option<(WidgetId, RectI)> {
    let name = format!("StatusPic{slot_index}");
    let id = screen.tree.find(&name)?;
    let widget = screen.tree.widget(id)?;
    let width = if widget.local.width > 0 {
        widget.local.width
    } else {
        DEFAULT_STATUS_ICON_SIZE
    };
    let height = if widget.local.height > 0 {
        widget.local.height
    } else {
        DEFAULT_STATUS_ICON_SIZE
    };
    Some((
        id,
        RectI::new(widget.local.x, widget.local.y, width, height),
    ))
}

fn resolve_status_sprite_key(screen: &OpenScreen, status_id: u16) -> Option<SpriteKey> {
    if status_id <= MAX_DIRECT_STATUS_ID {
        let name = format!("StatusPic{status_id}");
        let id = screen.tree.find(&name)?;
        let path = screen.tree.widget(id)?.props.get_bytes("Image")?;
        return (!path.is_empty()).then(|| SpriteKey::from_path_bytes(path, 0));
    }
    if (CUSTOM_STATUS_ID_MIN..=CUSTOM_STATUS_ID_MAX).contains(&status_id) {
        let id = screen.tree.find("CustomStatePic")?;
        let widget = screen.tree.widget(id)?;
        let mut images = Vec::with_capacity(MAX_CUSTOM_STATE_IMAGES);
        for idx in 0..MAX_CUSTOM_STATE_IMAGES {
            let key = format!("Image_{idx}");
            if let Some(path) = widget.props.get_bytes(&key).filter(|p| !p.is_empty()) {
                images.push(path);
            }
        }
        let custom_idx = usize::from(status_id - CUSTOM_STATUS_ID_MIN);
        let path = images.get(custom_idx).or_else(|| images.first()).copied()?;
        return Some(SpriteKey::from_path_bytes(path, 0));
    }
    None
}

pub fn draw_legacy_role_status_overlay(
    screen: &OpenScreen,
    session: &GameSession,
    local_statuses: &[LocalStatusDescriptor],
    part: &mut DrawList,
    viewport: (i32, i32),
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_ROLE_STATUS_HASH {
        return;
    }
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let root_origin = (root.absolute.x, root.absolute.y);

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
        ("Exp", compute_banked_exp_progress(session).2),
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

    if local_statuses.is_empty() {
        return;
    }

    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let offset = status_pic_offset(screen);
    let timer_widget = screen.tree.find("txtStatusLeftTime").unwrap_or(screen.root);

    for (slot_idx, status) in local_statuses.iter().take(MAX_STATUS_SLOTS).enumerate() {
        let Some(sprite_key) = resolve_status_sprite_key(screen, status.status_id) else {
            continue;
        };
        let Some((slot_widget, slot_rect)) = status_slot_rect(screen, slot_idx) else {
            continue;
        };
        let icon_rect = RectI::new(
            root_origin
                .0
                .saturating_add(slot_rect.x)
                .saturating_add(offset.0),
            root_origin
                .1
                .saturating_add(slot_rect.y)
                .saturating_add(offset.1),
            slot_rect.width,
            slot_rect.height,
        );
        let icon_scissor = icon_rect.intersect(&viewport_rect);
        if !icon_scissor.is_empty() && sprite_exists(sprite_key.hash) {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: slot_widget,
                key: sprite_key,
                dst: icon_rect,
                tint: [255, 255, 255, 255],
                scissor: icon_scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        }

        let timer_rect = RectI::new(
            icon_rect.x.saturating_sub(1),
            icon_rect
                .y
                .saturating_add(icon_rect.height)
                .saturating_add(8),
            icon_rect.width.saturating_add(2).max(22),
            14,
        );
        let timer_scissor = RectI::new(
            timer_rect.x.saturating_sub(8),
            timer_rect.y,
            timer_rect.width.saturating_add(16),
            timer_rect.height.saturating_add(2),
        )
        .intersect(&viewport_rect);
        if !timer_scissor.is_empty() {
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: timer_widget,
                text: Arc::from(format_status_remaining_time(status.remaining_seconds)),
                font: 12,
                color: [255, 255, 255],
                border: Some([9, 9, 9]),
                rect: timer_rect,
                h_align: 1,
                v_align: 0,
                multiline: false,
                row_space: 0,
                scissor: timer_scissor,
            }));
            part.stats.texts += 1;
        }
    }
}
