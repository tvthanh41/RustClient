use std::sync::Arc;

use super::super::ui_helpers::find_section_ci;
use jx2_app::GameSession;
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI, SpriteKey, UiQuad,
    UiTextCmd, WidgetFlags, WndClass,
};

use super::{
    hide_widget_by_name, is_widget_tree_visible, push_skill_cooldown_sweep,
    set_widget_class_and_script, SkillBarSelectorMode, SkillBarSelectorState,
    SkillLevelPickerState, HUD_DRAW_TAG, LEGACY_SKILL_BAR_HASH, SCRIPT_SKILLBAR_LEFT,
    SCRIPT_SKILLBAR_RIGHT,
};

const SKILL_BAR_CHILD_SECTIONS: [&str; 5] = [
    "ImediaRightSkill",
    "RightUseLevelNum",
    "ImediaLeftSkill",
    "LeftUseLevelNum",
    "txtCurBooks",
];

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §4.
pub fn prepare_legacy_skill_bar_layout(doc: &mut LayoutDoc) {
    doc.hash = LEGACY_SKILL_BAR_HASH;
    let Some(wnd_main_idx) = find_section_ci(doc, "wndMain").or(doc.root) else {
        return;
    };
    let wnd_main_name = Arc::clone(&doc.sections[wnd_main_idx].name);
    for (idx, sec) in doc.sections.iter_mut().enumerate() {
        if idx == wnd_main_idx || sec.parent_index.is_some() {
            continue;
        }
        if SKILL_BAR_CHILD_SECTIONS
            .iter()
            .any(|name| sec.name.eq_ignore_ascii_case(name))
        {
            sec.parent = Some(Arc::clone(&wnd_main_name));
            sec.parent_index = Some(wnd_main_idx);
            sec.implicit_parent = false;
            sec.explicit
                .insert("._Parent", RawValue::text(wnd_main_name.as_ref()));
            if let Some(resolved) = sec.resolved.as_mut() {
                resolved.insert("._Parent", RawValue::text(wnd_main_name.as_ref()));
            }
        }
    }
    doc.root = Some(wnd_main_idx);
}

// See docs/evidence/minimap-radar-and-world-hud-assembly.md Addendum §4.
// See docs/evidence/mount-sync-skillbar-and-cast-gates.md §2.
pub fn bind_legacy_skill_bar_widgets(screen: &mut OpenScreen) {
    if screen.hash != LEGACY_SKILL_BAR_HASH {
        return;
    }
    if let Some(root) = screen.tree.widget_mut(screen.root) {
        root.flags.remove(WidgetFlags::DUMMY);
        root.flags.insert(WidgetFlags::PENETRABLE);
    }
    hide_widget_by_name(screen, "txtCurBooks");
    for name in ["LeftUseLevelNum", "RightUseLevelNum"] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndText;
                w.flags.remove(WidgetFlags::DUMMY);
                w.flags.insert(WidgetFlags::PENETRABLE);
                w.props.insert("$Text", RawValue::text(""));
            }
        }
    }
    for (name, script) in [
        ("ImediaLeftSkill", SCRIPT_SKILLBAR_LEFT),
        ("ImediaRightSkill", SCRIPT_SKILLBAR_RIGHT),
    ] {
        set_widget_class_and_script(screen, name, WndClass::WndButton, Some(script));
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::DUMMY);
            }
        }
    }
}

pub(crate) fn draw_f5_level_picker_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    picker: SkillLevelPickerState,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let icon_key = session
        .sim
        .world
        .skills
        .icon_path_bytes(picker.skill_id)
        .filter(|path| !path.is_empty())
        .map(|path| SpriteKey::from_path_bytes(path, 0))
        .unwrap_or(SpriteKey::SOLID);
    let max_slots = picker.max_level.min(20);
    for i in 0..max_slots {
        let box_name = format!("SkillBox_{i}");
        let Some(wid) = screen.tree.find(&box_name) else {
            continue;
        };
        if !is_widget_tree_visible(&screen.tree, wid) {
            continue;
        }
        let Some(w) = screen.tree.widget(wid) else {
            continue;
        };
        let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
        if scissor.is_empty() {
            continue;
        }
        if icon_key == SpriteKey::SOLID {
            append_solid_box(
                part,
                wid,
                w.absolute,
                [36, 42, 56, 220],
                [110, 124, 148, 255],
                scissor,
            );
        } else {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: wid,
                key: icon_key,
                dst: w.absolute,
                tint: [255, 255, 255, 255],
                scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        }
        push_skill_cooldown_sweep(part, wid, w.absolute, scissor, session, picker.skill_id);
        let label_rect = RectI::new(
            w.absolute.x,
            w.absolute.y + w.absolute.height - 15,
            (w.absolute.width - 2).max(1),
            14,
        );
        let label_scissor = label_rect.intersect(&w.clip).intersect(&viewport_rect);
        if !label_scissor.is_empty() {
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: wid,
                text: Arc::from((i + 1).to_string()),
                font: 12,
                color: [166, 255, 202],
                border: Some([0, 0, 0]),
                rect: label_rect,
                h_align: 2,
                v_align: 2,
                multiline: false,
                row_space: 0,
                scissor: label_scissor,
            }));
            part.stats.texts += 1;
        }
    }
}

pub fn draw_legacy_skill_bar_overlay(
    screen: &OpenScreen,
    session: &GameSession,
    part: &mut DrawList,
) {
    if screen.hash != LEGACY_SKILL_BAR_HASH {
        return;
    }
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    draw_skill_bar_slot(
        screen,
        session,
        part,
        "ImediaLeftSkill",
        "LeftUseLevelNum",
        session.left_skill,
    );
    draw_skill_bar_slot(
        screen,
        session,
        part,
        "ImediaRightSkill",
        "RightUseLevelNum",
        session.right_skill,
    );
}

fn draw_skill_bar_slot(
    screen: &OpenScreen,
    session: &GameSession,
    part: &mut DrawList,
    slot_name: &str,
    level_name: &str,
    selected: Option<(u16, u8)>,
) {
    let Some((skill_id, level)) = selected else {
        return;
    };

    let icon_key = session
        .sim
        .world
        .skills
        .icon_path_bytes(skill_id)
        .filter(|path| !path.is_empty())
        .map(|path| SpriteKey::from_path_bytes(path, 0))
        .unwrap_or(SpriteKey::SOLID);

    if let Some(wid) = screen.tree.find(slot_name) {
        if let Some(widget) = screen.tree.widget(wid) {
            if !widget.flags.contains(WidgetFlags::HIDDEN)
                && !widget.absolute.is_empty()
                && !widget.clip.is_empty()
            {
                if icon_key == SpriteKey::SOLID {
                    append_solid_box(
                        part,
                        wid,
                        widget.absolute,
                        [48, 58, 76, 210],
                        [120, 130, 150, 255],
                        widget.clip,
                    );
                } else {
                    part.items.push(DrawItem::Quad(UiQuad {
                        widget: wid,
                        key: icon_key,
                        dst: widget.absolute,
                        tint: [255, 255, 255, 255],
                        scissor: widget.clip,
                        stretch: true,
                        src: None,
                    }));
                    part.stats.quads += 1;
                }
                push_skill_cooldown_sweep(
                    part,
                    wid,
                    widget.absolute,
                    widget.clip,
                    session,
                    skill_id,
                );
            }
        }
    }

    let level_text: Arc<str> = Arc::from(format!("{level}"));
    if let Some(wid) = screen.tree.find(level_name) {
        if let Some(widget) = screen.tree.widget(wid) {
            if !widget.flags.contains(WidgetFlags::HIDDEN)
                && !widget.absolute.is_empty()
                && !widget.clip.is_empty()
            {
                let font = widget.props.get_i32("Font").unwrap_or(12).clamp(1, 64) as u16;
                let color = widget.props.get_color("Color").unwrap_or([255, 255, 255]);
                let border = widget.props.get_color("BorderColor").or(Some([0, 0, 0]));
                let h_align = widget.props.get_i32("HAlign").unwrap_or(1).clamp(0, 2) as u8;
                let v_align = widget.props.get_i32("VAlign").unwrap_or(1).clamp(0, 2) as u8;
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: wid,
                    text: Arc::clone(&level_text),
                    font,
                    color,
                    border,
                    rect: widget.absolute,
                    h_align,
                    v_align,
                    multiline: false,
                    row_space: 0,
                    scissor: widget.clip,
                }));
                part.stats.texts += 1;
            }
        }
    }
}

/// Hit-tests `KUiSkillTree` (`0x49ed0636`) popup cells and returns `(skill_id, level)`.
#[must_use]
pub fn skill_tree_popup_skill_at(
    state: &SkillBarSelectorState,
    session: &GameSession,
    viewport: (i32, i32),
    point: PointI,
) -> Option<(u16, u8)> {
    let (_, cells) = state.layout_cells(session, viewport)?;
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    cells
        .into_iter()
        .find(|cell| cell.rect.intersect(&viewport_rect).contains(point))
        .map(|cell| (cell.skill_id, cell.level))
}

/// Draws the `KUiSkillTree` (`0x49ed0636`) popup backdrop, skill icons, and level texts.
pub fn draw_skill_tree_popup_overlay(
    state: &SkillBarSelectorState,
    session: &GameSession,
    viewport: (i32, i32),
    part: &mut DrawList,
) {
    let Some((window_rect, cells)) = state.layout_cells(session, viewport) else {
        return;
    };
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let window_clip = window_rect.intersect(&viewport_rect);
    if window_clip.is_empty() {
        return;
    }
    append_solid_box(
        part,
        HUD_DRAW_TAG,
        window_rect,
        [18, 22, 32, 220],
        [108, 122, 148, 255],
        window_clip,
    );
    let selected_id = match state.active {
        Some(SkillBarSelectorMode::Left) => session.left_skill.map(|(id, _)| id),
        Some(SkillBarSelectorMode::Right) => session.right_skill.map(|(id, _)| id),
        None => None,
    };
    for cell in cells {
        let scissor = cell.rect.intersect(&viewport_rect);
        if scissor.is_empty() {
            continue;
        }
        let icon_key = session
            .sim
            .world
            .skills
            .icon_path_bytes(cell.skill_id)
            .filter(|path| !path.is_empty())
            .map(|path| SpriteKey::from_path_bytes(path, 0))
            .unwrap_or(SpriteKey::SOLID);
        if icon_key == SpriteKey::SOLID {
            append_solid_box(
                part,
                HUD_DRAW_TAG,
                cell.rect,
                [42, 50, 68, 220],
                [120, 134, 160, 255],
                scissor,
            );
        } else {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: HUD_DRAW_TAG,
                key: icon_key,
                dst: cell.rect,
                tint: [255, 255, 255, 255],
                scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        }
        push_skill_cooldown_sweep(
            part,
            HUD_DRAW_TAG,
            cell.rect,
            scissor,
            session,
            cell.skill_id,
        );
        if selected_id == Some(cell.skill_id) {
            let border = [255, 224, 112, 255];
            for edge in [
                RectI::new(cell.rect.x, cell.rect.y, cell.rect.width, 1),
                RectI::new(
                    cell.rect.x,
                    cell.rect.y + cell.rect.height - 1,
                    cell.rect.width,
                    1,
                ),
                RectI::new(cell.rect.x, cell.rect.y, 1, cell.rect.height),
                RectI::new(
                    cell.rect.x + cell.rect.width - 1,
                    cell.rect.y,
                    1,
                    cell.rect.height,
                ),
            ] {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: HUD_DRAW_TAG,
                    key: SpriteKey::SOLID,
                    dst: edge,
                    tint: border,
                    scissor,
                    stretch: true,
                    src: None,
                }));
                part.stats.quads += 1;
            }
        }
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: HUD_DRAW_TAG,
            text: Arc::from(cell.level.to_string()),
            font: 11,
            color: [255, 232, 128],
            border: Some([0, 0, 0]),
            rect: RectI::new(
                cell.rect.x + 2,
                cell.rect.y + 2,
                (cell.rect.width - 4).max(1),
                (cell.rect.height - 4).max(1),
            ),
            h_align: 2,
            v_align: 2,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        part.stats.texts += 1;
    }
}
