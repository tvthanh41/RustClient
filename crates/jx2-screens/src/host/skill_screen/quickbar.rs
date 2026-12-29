use std::num::NonZeroU16;
use std::sync::Arc;

use super::super::ui_helpers::find_section_ci;
use jx2_app::GameSession;
use jx2_item::ItemTemplate;
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, QuickBarHudModel, RawValue,
    RectI, SpriteKey, UiQuad, UiTextCmd, WidgetFlags, WndClass,
};

use super::{
    hide_widget_by_name, is_widget_tree_visible, push_skill_cooldown_sweep,
    set_widget_class_and_script, strip_missing_sprites, PendingSkillDrag, SkillUiState,
    HUD_DRAW_TAG, LEGACY_QUICKBAR_HASH, SCRIPT_QB_EXPAND, SCRIPT_QB_LOCK, SCRIPT_QB_NEXT_PAGE,
    SCRIPT_QB_PREV_PAGE, SCRIPT_QB_UNLOCK,
};

fn is_resolution_variant_section(doc: &LayoutDoc, sec: &jx2_ui::WidgetDef) -> bool {
    if sec.type_declared || sec.parent.is_some() {
        return false;
    }
    let Some((base, suffix)) = sec.name.rsplit_once('_') else {
        return false;
    };
    if !matches!(suffix, "01" | "02" | "03") {
        return false;
    }
    find_section_ci(doc, base)
        .is_some_and(|idx| doc.sections[idx].get_bool("AutoAglin") == Some(true))
}

fn quickbar_subbar_target_pos(
    main_abs_y: i32,
    main_h: i32,
    bar_interval_y: Option<i32>,
    bar_offset_up: Option<&[i32]>,
    sub_local: RectI,
) -> Option<(i32, i32)> {
    if bar_interval_y.is_none() && bar_offset_up.is_none() {
        return None;
    }
    let left = bar_offset_up
        .and_then(|v| v.first().copied())
        .unwrap_or(sub_local.x);
    let sub_h = sub_local.height.max(36);
    let row_step = bar_interval_y.unwrap_or(sub_h).max(sub_h);
    let top = if main_abs_y <= 300 {
        main_h.max(sub_h)
    } else {
        -row_step
    };
    Some((left, top))
}

fn sync_quickbar_subbar_geometry(screen: &mut OpenScreen) {
    let Some(sub_id) = screen.tree.find("SubBar") else {
        return;
    };
    let Some(main_w) = screen.tree.widget(screen.root) else {
        return;
    };
    let Some(sub_w) = screen.tree.widget(sub_id) else {
        return;
    };
    let bar_interval_y = main_w.props.get_i32("BarIntervalY");
    let bar_offset_up = main_w.props.get_csv("BarOffset_Up");
    let Some((left, top)) = quickbar_subbar_target_pos(
        main_w.absolute.y,
        main_w.local.height,
        bar_interval_y,
        bar_offset_up.as_deref(),
        sub_w.local,
    ) else {
        return;
    };
    let target = RectI::new(left, top, sub_w.local.width, sub_w.local.height);
    if sub_w.local != target {
        screen.tree.set_local_rect(sub_id, target);
    }
}

/// Normalizes a legacy QuickBar (`0xf6ac8088`) layout document.
pub fn prepare_legacy_quickbar_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_QUICKBAR_HASH;
    let Some(main_idx) = find_section_ci(&doc, "Main").or(doc.root) else {
        return doc;
    };
    let main_name = Arc::clone(&doc.sections[main_idx].name);
    let sub_idx = find_section_ci(&doc, "SubBar");

    for idx in 0..doc.sections.len() {
        if idx == main_idx || is_resolution_variant_section(&doc, &doc.sections[idx]) {
            continue;
        }
        let sec = &mut doc.sections[idx];
        if sec.parent.is_some() {
            continue;
        }
        let is_subbar_child = sub_idx.is_some()
            && [
                "SubBarImg",
                "BarPageNum",
                "BarBox_0",
                "BarSpecialNum_0",
                "BarLock",
                "BarUnlock",
            ]
            .iter()
            .any(|name| sec.name.eq_ignore_ascii_case(name));
        if is_subbar_child {
            let s_idx = sub_idx.unwrap();
            let sub_name = Arc::clone(&doc.sections[s_idx].name);
            let sec = &mut doc.sections[idx];
            sec.parent = Some(Arc::clone(&sub_name));
            sec.parent_index = Some(s_idx);
            sec.implicit_parent = false;
            sec.explicit
                .insert("._Parent", RawValue::text(sub_name.as_ref()));
            if let Some(resolved) = sec.resolved.as_mut() {
                resolved.insert("._Parent", RawValue::text(sub_name.as_ref()));
            }
        } else {
            sec.parent = Some(Arc::clone(&main_name));
            sec.parent_index = Some(main_idx);
            sec.implicit_parent = false;
            sec.explicit
                .insert("._Parent", RawValue::text(main_name.as_ref()));
            if let Some(resolved) = sec.resolved.as_mut() {
                resolved.insert("._Parent", RawValue::text(main_name.as_ref()));
            }
        }
    }

    if let Some(s_idx) = sub_idx {
        let main_sec = &doc.sections[main_idx];
        let main_top = main_sec.get_i32("Top").unwrap_or(554);
        let main_h = main_sec
            .get_i32("Height")
            .or_else(|| main_sec.get_i32("Heigh"))
            .unwrap_or(44);
        let bar_interval_y = main_sec.get_i32("BarIntervalY");
        let bar_offset_up = main_sec.get_csv("BarOffset_Up");
        let sub_sec = &doc.sections[s_idx];
        let sub_local = RectI::new(
            sub_sec.get_i32("Left").unwrap_or(0),
            sub_sec.get_i32("Top").unwrap_or(0),
            sub_sec.get_i32("Width").unwrap_or(350),
            sub_sec
                .get_i32("Height")
                .or_else(|| sub_sec.get_i32("Heigh"))
                .unwrap_or(44),
        );
        if sub_local.y >= 0 {
            if let Some((left, top)) = quickbar_subbar_target_pos(
                main_top,
                main_h,
                bar_interval_y,
                bar_offset_up.as_deref(),
                sub_local,
            ) {
                let sub_sec = &mut doc.sections[s_idx];
                sub_sec
                    .explicit
                    .insert("Left", RawValue::text(left.to_string()));
                sub_sec
                    .explicit
                    .insert("Top", RawValue::text(top.to_string()));
                if let Some(resolved) = sub_sec.resolved.as_mut() {
                    resolved.insert("Left", RawValue::text(left.to_string()));
                    resolved.insert("Top", RawValue::text(top.to_string()));
                }
            }
        }
    }

    doc.root = Some(main_idx);
    doc
}

/// Binds native widget classes, scripts, and collapsed sub-bar visibility on the legacy QuickBar (`0xf6ac8088`).
pub fn bind_legacy_quickbar_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash != LEGACY_QUICKBAR_HASH {
        return;
    }
    if let Some(main_id) = screen.tree.find("Main").or(Some(screen.root)) {
        if let Some(w) = screen.tree.widget_mut(main_id) {
            w.flags.remove(WidgetFlags::DUMMY);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
    }
    set_widget_class_and_script(
        screen,
        "BtnMainPrePage",
        WndClass::WndButton,
        Some(SCRIPT_QB_PREV_PAGE),
    );
    set_widget_class_and_script(
        screen,
        "BtnMainNextPage",
        WndClass::WndButton,
        Some(SCRIPT_QB_NEXT_PAGE),
    );
    for hidden in [
        "SubBar",
        "SubBarImg",
        "BarPageNum",
        "BarBox_0",
        "BarSpecialNum_0",
        "BarLock",
        "BarUnlock",
        "BtnClose",
        "BtnHelp",
        "BtnMainPand",
        "MainBox_0",
        "ShortKeyNum_0",
        "SpecialNum_0",
    ] {
        hide_widget_by_name(screen, hidden);
    }

    strip_missing_sprites(screen, sprite_exists);
    set_widget_class_and_script(
        screen,
        "BtnMainExpand",
        WndClass::WndButton,
        Some(SCRIPT_QB_EXPAND),
    );
    if let Some(id) = screen.tree.find("BtnMainExpand") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DISABLED);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
        screen.set_button_checked(id, false);
    }
    set_widget_class_and_script(screen, "BarLock", WndClass::WndButton, Some(SCRIPT_QB_LOCK));
    set_widget_class_and_script(
        screen,
        "BarUnlock",
        WndClass::WndButton,
        Some(SCRIPT_QB_UNLOCK),
    );
    for lock_btn in ["BarLock", "BarUnlock"] {
        if let Some(id) = screen.tree.find(lock_btn) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.remove(WidgetFlags::INTERACTIVE);
                w.flags.insert(WidgetFlags::HIDDEN);
            }
        }
    }
    sync_quickbar_subbar_geometry(screen);
}

/// Synchronizes QuickBar (`0xf6ac8088`) expand/collapse and `BarLock`/`BarUnlock` widget states.
pub(crate) fn sync_legacy_quickbar_state(screen: &mut OpenScreen, expanded: bool, locked: bool) {
    if screen.hash != LEGACY_QUICKBAR_HASH {
        return;
    }
    sync_quickbar_subbar_geometry(screen);
    if let Some(id) = screen.tree.find("BtnMainExpand") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DISABLED);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        }
        screen.set_button_checked(id, expanded);
    }
    for name in ["SubBar", "SubBarImg", "BarPageNum"] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, !expanded);
                if name == "SubBar" {
                    w.flags.set(WidgetFlags::INTERACTIVE, expanded);
                    w.flags.remove(WidgetFlags::DUMMY);
                }
            }
        }
    }
    for template_only in ["BarBox_0", "BarSpecialNum_0"] {
        hide_widget_by_name(screen, template_only);
    }
    let show_lock = expanded && !locked;
    let show_unlock = expanded && locked;
    for (name, visible) in [("BarLock", show_lock), ("BarUnlock", show_unlock)] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.flags.set(WidgetFlags::HIDDEN, !visible);
                w.flags.set(WidgetFlags::DISABLED, !visible);
                w.flags.set(WidgetFlags::INTERACTIVE, visible);
            }
        }
    }
}

/// Toggles QuickBar sub-bar expansion and updates widget visibility/check state.
pub(crate) fn toggle_legacy_quickbar_expand(
    state: &mut SkillUiState,
    screen: &mut OpenScreen,
) -> bool {
    state.quickbar_expanded = !state.quickbar_expanded;
    sync_legacy_quickbar_state(screen, state.quickbar_expanded, state.quickbar_locked);
    state.quickbar_expanded
}

/// Updates QuickBar lock state and swaps `BarLock` / `BarUnlock` visibility when expanded.
pub(crate) fn set_legacy_quickbar_locked(
    state: &mut SkillUiState,
    screen: &mut OpenScreen,
    locked: bool,
) -> bool {
    state.quickbar_locked = locked;
    sync_legacy_quickbar_state(screen, state.quickbar_expanded, state.quickbar_locked);
    state.quickbar_locked
}

/// Returns the 8 QuickBar expanded sub-bar slot rectangles when `SubBar` is visible.
pub(crate) fn legacy_quickbar_subbar_slot_rects(
    screen: &OpenScreen,
    _viewport: (i32, i32),
) -> Option<[RectI; 8]> {
    if screen.hash != LEGACY_QUICKBAR_HASH {
        return None;
    }
    let main_w = screen.tree.widget(screen.root)?;
    let sub_id = screen.tree.find("SubBar")?;
    let sub_w = screen.tree.widget(sub_id)?;
    if main_w.flags.contains(WidgetFlags::HIDDEN) || sub_w.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let interval_x = sub_w
        .props
        .get_i32("BoxIntervalX")
        .or_else(|| main_w.props.get_i32("BoxIntervalX"))
        .unwrap_or(42);
    let base = screen
        .tree
        .find("BarBox_0")
        .and_then(|id| screen.tree.widget(id))
        .map(|w| {
            // `BarBox_0` in `0xf6ac8088` has `Left=-1` relative to `SubBar`; clamp to subbar bounds.
            let x = w.absolute.x.max(sub_w.absolute.x);
            let y = w.absolute.y.max(sub_w.absolute.y);
            RectI::new(x, y, w.absolute.width.max(36), w.absolute.height.max(36))
        })
        .unwrap_or_else(|| RectI::new(sub_w.absolute.x, sub_w.absolute.y, 36, 36));
    Some(std::array::from_fn(|col| {
        RectI::new(
            base.x + (col as i32) * interval_x,
            base.y,
            base.width,
            base.height,
        )
    }))
}

pub(crate) fn slot_rects(viewport_height: i32) -> [RectI; 8] {
    let y = viewport_height.saturating_sub(52).max(0);
    std::array::from_fn(|col| RectI::new(16 + col as i32 * 44, y, 40, 40))
}

pub(crate) fn clipped_slot_rects(viewport: (i32, i32)) -> [RectI; 8] {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    slot_rects(viewport.1).map(|rect| rect.intersect(&viewport_rect))
}

pub(crate) fn quickbar_slot_at(viewport: (i32, i32), pos: PointI) -> Option<u8> {
    clipped_slot_rects(viewport)
        .into_iter()
        .position(|rect| !rect.is_empty() && rect.contains(pos))
        .map(|col| col as u8)
}

pub(crate) fn legacy_quickbar_slot_rects(
    screen: &OpenScreen,
    viewport: (i32, i32),
) -> Option<[RectI; 8]> {
    if screen.hash != LEGACY_QUICKBAR_HASH {
        return None;
    }
    let main_w = screen.tree.widget(screen.root)?;
    if main_w.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let _ = viewport;
    let interval_x = main_w.props.get_i32("BoxIntervalX").unwrap_or(42);
    let base = screen
        .tree
        .find("MainBox_0")
        .and_then(|id| screen.tree.widget(id))
        .map(|w| {
            RectI::new(
                w.absolute.x,
                w.absolute.y,
                w.absolute.width.max(36),
                w.absolute.height.max(36),
            )
        })
        .unwrap_or_else(|| RectI::new(main_w.absolute.x + 50, main_w.absolute.y + 4, 36, 36));
    Some(std::array::from_fn(|col| {
        RectI::new(
            base.x + (col as i32) * interval_x,
            base.y,
            base.width,
            base.height,
        )
    }))
}

/// Returns `(is_subbar, col)` for a main-bar or visible `SubBar` QuickBar slot at `pos`.
pub fn legacy_quickbar_slot_target_at(shell: &DawnUiShell, pos: PointI) -> Option<(bool, u8)> {
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == LEGACY_QUICKBAR_HASH && shell.accepts_input(s.id))?;
    if let Some(col) = legacy_quickbar_slot_rects(screen, viewport)?
        .into_iter()
        .position(|rect| {
            let clipped = rect.intersect(&viewport_rect);
            !clipped.is_empty() && clipped.contains(pos)
        })
    {
        return Some((false, col as u8));
    }
    let sub_rects = legacy_quickbar_subbar_slot_rects(screen, viewport)?;
    sub_rects
        .into_iter()
        .position(|rect| {
            let clipped = rect.intersect(&viewport_rect);
            !clipped.is_empty() && clipped.contains(pos)
        })
        .map(|col| (true, col as u8))
}

pub(crate) fn draw_pending_skill_drag_cursor(
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    pending: PendingSkillDrag,
    cursor: PointI,
) {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let dst = RectI::new(cursor.x - 18, cursor.y - 18, 36, 36);
    let scissor = dst.intersect(&viewport_rect);
    if scissor.is_empty() {
        return;
    }
    let icon_key = session
        .sim
        .world
        .skills
        .icon_path_bytes(pending.skill_id)
        .filter(|path| !path.is_empty())
        .map(|path| SpriteKey::from_path_bytes(path, 0))
        .unwrap_or(SpriteKey::SOLID);
    if icon_key == SpriteKey::SOLID {
        append_solid_box(
            part,
            HUD_DRAW_TAG,
            dst,
            [42, 54, 74, 220],
            [166, 255, 202, 255],
            scissor,
        );
    } else {
        part.items.push(DrawItem::Quad(UiQuad {
            widget: HUD_DRAW_TAG,
            key: icon_key,
            dst,
            tint: [255, 255, 255, 220],
            scissor,
            stretch: true,
            src: None,
        }));
        part.stats.quads += 1;
    }
}

pub(crate) fn draw_quickbar_hud(viewport: (i32, i32), session: &GameSession) -> DrawList {
    let mut list = DrawList::default();
    let rects = slot_rects(viewport.1);
    let clipped = clipped_slot_rects(viewport);

    for (rect, scissor) in rects.into_iter().zip(clipped) {
        if !scissor.is_empty() {
            append_solid_box(
                &mut list,
                HUD_DRAW_TAG,
                rect,
                [24, 28, 38, 210],
                [110, 120, 140, 255],
                scissor,
            );
        }
    }

    let views = session.quickbar_page_views(0);
    let model = QuickBarHudModel {
        slot_rects: rects,
        widget: HUD_DRAW_TAG,
    };
    for sweep in model.build_cooldown_sweeps(&views, &clipped) {
        list.items.push(DrawItem::CooldownSweep(sweep));
    }

    for view in &views {
        let Some(entry) = view.entry else {
            continue;
        };
        if entry.entry_type == 0 {
            continue;
        }
        let Some(&rect) = rects.get(usize::from(view.col)) else {
            continue;
        };
        let Some(&scissor) = clipped.get(usize::from(view.col)) else {
            continue;
        };
        if scissor.is_empty() {
            continue;
        }
        list.items.push(DrawItem::Text(UiTextCmd {
            widget: HUD_DRAW_TAG,
            text: Arc::from(entry.entry_id.to_string()),
            font: 12,
            color: [255, 255, 255],
            border: Some([0, 0, 0]),
            rect,
            h_align: 1,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        list.stats.texts += 1;
    }

    list
}

struct QuickBarRowSpec<'a> {
    page: u8,
    rects: [RectI; 8],
    base_box_name: &'a str,
    special_num_name: &'a str,
    page_num_name: &'a str,
    clip_rect: RectI,
    show_hotkeys: bool,
}

fn draw_quickbar_row(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport_rect: RectI,
    session: &GameSession,
    spec: QuickBarRowSpec<'_>,
) {
    let special_spec = {
        let base_box = screen
            .tree
            .find(spec.base_box_name)
            .and_then(|id| screen.tree.widget(id));
        let sn = screen
            .tree
            .find(spec.special_num_name)
            .and_then(|id| screen.tree.widget(id));
        match (base_box, sn) {
            (Some(b), Some(s)) => {
                let w = if s.local.width > 0 { s.local.width } else { 13 };
                let h = s
                    .props
                    .get_i32("Height")
                    .or_else(|| s.props.get_i32("Heigh"))
                    .filter(|&h| h > 0)
                    .unwrap_or(12);
                let color = s.props.get_color("Color").unwrap_or([130, 202, 156]);
                let h_align = s.props.get_i32("HAlign").unwrap_or(2).clamp(0, 2) as u8;
                (
                    s.local.x - b.local.x,
                    s.local.y - b.local.y,
                    w,
                    h,
                    color,
                    h_align,
                )
            }
            _ => (5, 27, 13, 12, [130, 202, 156], 2),
        }
    };
    let clipped = spec.rects.map(|rect| rect.intersect(&viewport_rect));
    let views = session.quickbar_page_views(spec.page);

    let mut stack_counts = [None; 8];
    let mut skill_levels = [None; 8];
    for view in &views {
        let Some(entry) = view.entry else {
            continue;
        };
        if entry.entry_type == 0 {
            continue;
        }
        let col = usize::from(view.col);
        let Some(&rect) = spec.rects.get(col) else {
            continue;
        };
        let Some(&scissor) = clipped.get(col) else {
            continue;
        };
        if scissor.is_empty() {
            continue;
        }
        let icon_key = if entry.entry_type == 4 {
            if entry.sub_param > 0 {
                skill_levels[col] = Some(entry.sub_param);
            }
            u16::try_from(entry.entry_id)
                .ok()
                .and_then(|skill_id| session.sim.world.skills.icon_path_bytes(skill_id))
                .filter(|path| !path.is_empty())
                .map(|path| SpriteKey::from_path_bytes(path, 0))
                .unwrap_or(SpriteKey::SOLID)
        } else if entry.entry_type == 5 {
            let placed = u32::try_from(entry.entry_id)
                .ok()
                .and_then(|id| session.inventory()?.item(id));
            if let Some(qty) = placed
                .and_then(|p| p.item.quantity())
                .map(NonZeroU16::get)
                .filter(|&q| q > 1)
            {
                stack_counts[col] = Some(qty);
            }
            placed
                .and_then(|p| session.item_catalog()?.get(p.item.key))
                .and_then(ItemTemplate::resource_path)
                .filter(|path| !path.is_empty())
                .map(|path| SpriteKey::from_path_bytes(path, 0))
                .unwrap_or(SpriteKey::SOLID)
        } else {
            SpriteKey::SOLID
        };
        if icon_key == SpriteKey::SOLID {
            append_solid_box(
                part,
                screen.root,
                rect,
                [48, 58, 76, 210],
                [120, 130, 150, 255],
                scissor,
            );
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: screen.root,
                text: Arc::from(entry.entry_id.to_string()),
                font: 11,
                color: [255, 255, 255],
                border: Some([0, 0, 0]),
                rect,
                h_align: 1,
                v_align: 1,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        } else {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: screen.root,
                key: icon_key,
                dst: rect,
                tint: [255, 255, 255, 255],
                scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        }
        if entry.entry_type == 4 {
            if let Ok(skill_id) = u16::try_from(entry.entry_id) {
                push_skill_cooldown_sweep(part, screen.root, rect, scissor, session, skill_id);
            }
        }
    }

    for (col, (&rect, &scissor)) in spec.rects.iter().zip(clipped.iter()).enumerate() {
        if scissor.is_empty() {
            continue;
        }
        if spec.show_hotkeys {
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: screen.root,
                text: Arc::from((col + 1).to_string()),
                font: 11,
                color: [170, 170, 170],
                border: Some([0, 0, 0]),
                rect: RectI::new(rect.x + 2, rect.y + 1, rect.width - 2, 12),
                h_align: 0,
                v_align: 0,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        }
        if let Some(qty) = stack_counts[col] {
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: screen.root,
                text: Arc::from(qty.to_string()),
                font: 11,
                color: [255, 255, 255],
                border: Some([0, 0, 0]),
                rect,
                h_align: 2,
                v_align: 2,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        }
        if let Some(chosen_level) = skill_levels[col] {
            let (dx, dy, w, h, color, h_align) = special_spec;
            let special_rect = RectI::new(rect.x + dx, rect.y + dy, w, h);
            let special_scissor = special_rect.intersect(&spec.clip_rect);
            if !special_scissor.is_empty() {
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: screen.root,
                    text: Arc::from(chosen_level.to_string()),
                    font: 11,
                    color,
                    border: Some([0, 0, 0]),
                    rect: special_rect,
                    h_align,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: special_scissor,
                }));
                part.stats.texts += 1;
            }
        }
    }

    if let Some(page_id) = screen.tree.find(spec.page_num_name) {
        if let Some(w) = screen.tree.widget(page_id) {
            if !w.flags.contains(WidgetFlags::HIDDEN) {
                let page_rect = RectI::new(
                    w.absolute.x,
                    w.absolute.y,
                    w.absolute.width.max(18),
                    w.absolute.height.max(12),
                );
                let scissor = page_rect.intersect(&viewport_rect);
                if !scissor.is_empty() {
                    part.items.push(DrawItem::Text(UiTextCmd {
                        widget: page_id,
                        text: Arc::from((spec.page + 1).to_string()),
                        font: 11,
                        color: [255, 255, 255],
                        border: Some([0, 0, 0]),
                        rect: page_rect,
                        h_align: 1,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor,
                    }));
                    part.stats.texts += 1;
                }
            }
        }
    }
}

pub(crate) fn draw_legacy_quickbar_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    page: u8,
) {
    let Some(rects) = legacy_quickbar_slot_rects(screen, viewport) else {
        return;
    };
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let main_clip = screen
        .tree
        .widget(screen.root)
        .map(|w| w.absolute.intersect(&viewport_rect))
        .unwrap_or(viewport_rect);
    draw_quickbar_row(
        screen,
        part,
        viewport_rect,
        session,
        QuickBarRowSpec {
            page,
            rects,
            base_box_name: "MainBox_0",
            special_num_name: "SpecialNum_0",
            page_num_name: "MainPageNum",
            clip_rect: main_clip,
            show_hotkeys: true,
        },
    );

    if let Some(sub_rects) = legacy_quickbar_subbar_slot_rects(screen, viewport) {
        let sub_clip = screen
            .tree
            .find("SubBar")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute.intersect(&viewport_rect))
            .unwrap_or(viewport_rect);
        for (&rect, clipped) in sub_rects
            .iter()
            .zip(sub_rects.map(|r| r.intersect(&viewport_rect)))
        {
            if !clipped.is_empty() {
                append_solid_box(
                    part,
                    screen.root,
                    rect,
                    [20, 24, 34, 180],
                    [90, 102, 124, 220],
                    clipped,
                );
            }
        }
        draw_quickbar_row(
            screen,
            part,
            viewport_rect,
            session,
            QuickBarRowSpec {
                page: (page + 1) % 3,
                rects: sub_rects,
                base_box_name: "BarBox_0",
                special_num_name: "BarSpecialNum_0",
                page_num_name: "BarPageNum",
                clip_rect: sub_clip,
                show_hotkeys: false,
            },
        );
    }
}

/// Returns `(col, item_id)` when `cursor` hovers a QuickBar item slot (`entry_type == 5`)
/// backed by an exact owned item instance in `session.inventory()`.
pub(crate) fn hovered_quickbar_item(
    screen: &OpenScreen,
    session: &GameSession,
    skill_ui: &SkillUiState,
    viewport: (i32, i32),
    logical_pt: PointI,
) -> Option<(u8, u32)> {
    if screen.hash != LEGACY_QUICKBAR_HASH || !is_widget_tree_visible(&screen.tree, screen.root) {
        return None;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let rects = legacy_quickbar_slot_rects(screen, viewport)?;
    let col = rects.iter().position(|rect| {
        let clipped = rect.intersect(&viewport_rect);
        !clipped.is_empty() && clipped.contains(logical_pt)
    })?;
    let views = session.quickbar_page_views(skill_ui.quickbar_page);
    let entry = views
        .into_iter()
        .find(|v| usize::from(v.col) == col)
        .and_then(|v| v.entry)
        .filter(|e| e.entry_type == 5)?;
    let item_id = u32::try_from(entry.entry_id).ok()?;
    let placed = session.inventory()?.item(item_id)?;
    Some((col as u8, placed.item.id))
}
