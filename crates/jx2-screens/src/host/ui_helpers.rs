use std::sync::Arc;

use jx2_item::{split_copper, ItemCatalog, ItemKey, ItemTemplate, MAX_SILVER_COPPER};
use jx2_ui::{
    DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI, SpriteKey,
    UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

use crate::minimap::reparent_unlinked_to_root;

// Callers switched from sibling duplicates in TASK-24-02..TASK-24-05.
#[allow(dead_code)]
pub(crate) fn find_section_ci(doc: &LayoutDoc, name: &str) -> Option<usize> {
    doc.sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
}

pub(crate) fn clipped_rect(
    root: RectI,
    panel_clip: RectI,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> (RectI, RectI) {
    let rect = RectI::new(root.x + x, root.y + y, w, h);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

pub(crate) fn push_text(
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

/// Formats copper-denominated silver into `Xg Ys Zc` via `split_copper`.
pub(crate) fn format_copper(amount: i32) -> String {
    let denom = split_copper(amount);
    format!("{}g {}s {}c", denom.gold, denom.silver, denom.copper)
}

// Callers switched from sibling duplicates in TASK-24-05.
#[allow(dead_code)]
pub(crate) fn topmost_screen_matching(
    shell: &DawnUiShell,
    cursor: PointI,
    pred: impl Fn(u32) -> bool,
) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return pred(screen.hash).then_some(screen);
        }
    }
    None
}

pub(crate) fn hide_section(doc: &mut LayoutDoc, name: &str) {
    if let Some(sec) = doc
        .sections
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case(name))
    {
        sec.explicit.insert("Hide", RawValue::text("1"));
        if let Some(resolved) = sec.resolved.as_mut() {
            resolved.insert("Hide", RawValue::text("1"));
        }
    }
}

pub(crate) fn reparent_section(doc: &mut LayoutDoc, child: &str, parent: &str) {
    if let (Some(c_idx), Some(p_idx)) = (
        doc.sections
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(child)),
        doc.sections
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(parent)),
    ) {
        let p_name = doc.sections[p_idx].name.clone();
        let sec = &mut doc.sections[c_idx];
        sec.parent = Some(p_name.clone());
        sec.parent_index = Some(p_idx);
        sec.implicit_parent = false;
        sec.explicit
            .insert("._Parent", RawValue::text(p_name.as_ref()));
    }
}

pub(crate) fn set_section_class(doc: &mut LayoutDoc, name: &str, class: WndClass) {
    if let Some(sec) = doc
        .sections
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case(name))
    {
        sec.class = class;
    }
}

/// Resolves an item's `.spr` icon `SpriteKey` from `ItemCatalog`, falling back to `SpriteKey::SOLID`
/// when unmapped or missing from the mounted PAK archives.
pub(crate) fn resolve_item_icon_sprite(
    catalog: Option<&ItemCatalog>,
    key: ItemKey,
    mut sprite_exists: impl FnMut(u32) -> bool,
) -> SpriteKey {
    let Some(path) = catalog
        .and_then(|cat| cat.get(key))
        .and_then(ItemTemplate::resource_path)
        .filter(|path| !path.is_empty())
    else {
        return SpriteKey::SOLID;
    };
    let sprite = SpriteKey::from_path_bytes(path, 0);
    if !sprite_exists(sprite.hash) {
        return SpriteKey::SOLID;
    }
    sprite
}

/// Computes a grid cell rect inside a legacy `KWndObjectMatrix` bounding rect.
pub(crate) fn legacy_grid_cell_rect(
    grid_rect: RectI,
    panel_clip: RectI,
    cols: u8,
    rows: u8,
    gx: u8,
    gy: u8,
) -> (RectI, RectI) {
    let cols_i = i32::from(cols.max(1));
    let rows_i = i32::from(rows.max(1));
    let x0 = grid_rect.x + i32::from(gx) * grid_rect.width / cols_i;
    let x1 = grid_rect.x + (i32::from(gx) + 1) * grid_rect.width / cols_i;
    let y0 = grid_rect.y + i32::from(gy) * grid_rect.height / rows_i;
    let y1 = grid_rect.y + (i32::from(gy) + 1) * grid_rect.height / rows_i;
    let rect = RectI::new(x0, y0, (x1 - x0).max(1), (y1 - y0).max(1));
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

pub(crate) fn legacy_grid_cell_at(
    grid_rect: RectI,
    cols: u8,
    rows: u8,
    cursor: PointI,
) -> Option<(u8, u8)> {
    if !grid_rect.contains(cursor) || grid_rect.width <= 0 || grid_rect.height <= 0 {
        return None;
    }
    let gx = ((cursor.x - grid_rect.x) * i32::from(cols) / grid_rect.width)
        .clamp(0, i32::from(cols) - 1) as u8;
    let gy = ((cursor.y - grid_rect.y) * i32::from(rows) / grid_rect.height)
        .clamp(0, i32::from(rows) - 1) as u8;
    Some((gx, gy))
}

pub(crate) fn parse_gold_silver_coin_edits(
    screen: &OpenScreen,
    gold_name: &str,
    silver_name: &str,
    coin_name: &str,
) -> i32 {
    let parse_u64 = |name: &str| -> u64 {
        screen
            .tree
            .find(name)
            .map(|id| screen.edit_value(id))
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0)
    };
    let g = parse_u64(gold_name);
    let s = parse_u64(silver_name);
    let c = parse_u64(coin_name);
    let total = g
        .saturating_mul(10_000)
        .saturating_add(s.saturating_mul(100))
        .saturating_add(c);
    total.min(MAX_SILVER_COPPER as u64) as i32
}

pub(crate) fn set_edit_text(screen: &mut OpenScreen, name: &str, value: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if screen.edit_value(id) == value {
        return;
    }
    screen.set_edit_text(id, value);
}

pub(crate) fn set_text_prop(screen: &mut OpenScreen, name: &str, value: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        w.props.insert("$Text", RawValue::text(value));
    }
}

pub(crate) fn set_widget_visible(screen: &mut OpenScreen, name: &str, visible: bool) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        if visible {
            w.flags.remove(WidgetFlags::HIDDEN);
        } else {
            w.flags.insert(WidgetFlags::HIDDEN);
        }
    }
}

pub(crate) fn set_widget_enabled(screen: &mut OpenScreen, name: &str, enabled: bool) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        if enabled {
            w.flags.remove(WidgetFlags::DISABLED);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        } else {
            w.flags.insert(WidgetFlags::DISABLED);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }
}

pub(crate) fn ensure_button_idle_frame(screen: &mut OpenScreen, name: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        if w.props.get_i32("Up").is_none() {
            w.props.insert("Up", RawValue::text("0"));
        }
    }
}

pub(crate) fn set_widget_edit(
    screen: &mut OpenScreen,
    name: &str,
    max_len: &str,
    password: bool,
    min_height: Option<i32>,
) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let mut needs_reflow = false;
    if let Some(w) = screen.tree.widget_mut(id) {
        w.class = WndClass::WndEdit;
        w.flags.insert(WidgetFlags::INTERACTIVE);
        w.flags.remove(WidgetFlags::DUMMY);
        w.flags.remove(WidgetFlags::HIDDEN);
        w.props.insert("Font", RawValue::text("12"));
        w.props.insert("Color", RawValue::text("255,255,255"));
        w.props.insert("MaxLen", RawValue::text(max_len));
        if password {
            w.props.insert("Password", RawValue::text("1"));
        }
        if let Some(h) = min_height {
            if w.local.height < h || w.absolute.height < h {
                w.local.height = w.local.height.max(h);
                w.props
                    .insert("Height", RawValue::text(w.local.height.to_string()));
                needs_reflow = true;
            }
        }
    }
    if needs_reflow {
        screen.tree.reflow();
    }
    screen.clear_edit(id);
}

pub(crate) fn ensure_text_height(screen: &mut OpenScreen, name: &str, min_height: i32) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let mut needs_reflow = false;
    if let Some(w) = screen.tree.widget_mut(id) {
        if w.local.height < min_height || w.absolute.height < min_height {
            w.local.height = w.local.height.max(min_height);
            w.props
                .insert("Height", RawValue::text(w.local.height.to_string()));
            needs_reflow = true;
        }
    }
    if needs_reflow {
        screen.tree.reflow();
    }
}

pub(crate) fn widget_hit(screen: &OpenScreen, name: &str, cursor: PointI) -> bool {
    let Some(id) = screen.tree.find(name) else {
        return false;
    };
    let Some(w) = screen.tree.widget(id) else {
        return false;
    };
    if w.flags.contains(WidgetFlags::HIDDEN)
        || w.flags.contains(WidgetFlags::DISABLED)
        || !w.absolute.contains(cursor)
    {
        return false;
    }
    let mut parent = w.parent;
    let mut guard = 0;
    while let Some(pid) = parent {
        let Some(ancestor) = screen.tree.widget(pid) else {
            return false;
        };
        if ancestor.flags.contains(WidgetFlags::HIDDEN) {
            return false;
        }
        parent = ancestor.parent;
        guard += 1;
        if guard > 4096 {
            return false;
        }
    }
    true
}

pub(crate) fn prepare_legacy_parity_doc(archive_doc: &LayoutDoc, hash: u32) -> LayoutDoc {
    let mut doc = archive_doc.clone();
    doc.hash = hash;
    let root_name = doc
        .sections
        .first()
        .map(|s| s.name.to_string())
        .unwrap_or_else(|| "Main".to_owned());
    reparent_unlinked_to_root(&mut doc, &root_name);
    doc
}

// Retained intact for legacy overlay callers (docs/evidence/legacy-pak-ui-replacement-and-hash-recovery.md).
#[allow(dead_code)]
pub(crate) fn push_overlay_text(
    part: &mut DrawList,
    screen: &OpenScreen,
    clip: RectI,
    rect: RectI,
    text: &str,
    color: [u8; 3],
) {
    let scissor = rect.intersect(&clip);
    if scissor.is_empty() {
        return;
    }
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: screen.root,
        text: Arc::from(text),
        font: 12,
        color,
        border: Some([0, 0, 0]),
        rect,
        h_align: 0,
        v_align: 1,
        multiline: false,
        row_space: 2,
        scissor,
    }));
    part.stats.texts += 1;
}
