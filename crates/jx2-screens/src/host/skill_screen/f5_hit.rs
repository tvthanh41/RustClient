use jx2_app::GameSession;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{DawnUiShell, OpenScreen, PointI, RectI, ScreenId, UiTree, WidgetFlags, WidgetId};

use super::f5_book::{book_equip_slot_for_tab, book_tab_max_scroll};
use super::f5_layout::{listed_skills, visible_rows, SkillRow};
use super::f5_panel::{legacy_f5_learn_boxes, legacy_f5_skill_boxes};
use super::{
    is_f5_skills_hash, is_widget_tree_visible, SkillUiState, F5_SKILLS_HASH, LEGACY_F5_FRAME_HASH,
    LEGACY_SELECT_SKILL_LEVEL_HASH, MAX_VISIBLE_ROWS,
};

fn hit_f5_row(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
    learn_mode: bool,
) -> Option<(ScreenId, SkillRow)> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if screen.hash != F5_SKILLS_HASH || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    visible_rows(
        root.absolute,
        shell.viewport(),
        session,
        scroll_offset,
        learn_mode,
    )
    .into_iter()
    .find(|row| row.scissor.contains(cursor))
    .map(|row| (screen.id, row))
}

pub(crate) struct LegacyF5SkillHit {
    pub screen_id: ScreenId,
    pub skill_id: u16,
    pub learned_level: u8,
}

pub(crate) fn hit_legacy_f5_active_skill(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    learn_mode: bool,
    active_tab: u8,
) -> Option<LegacyF5SkillHit> {
    if learn_mode {
        return None;
    }
    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if top_screen.hash != LEGACY_F5_FRAME_HASH || !shell.accepts_input(top_screen.id) {
        return None;
    }
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if let Some(slot_idx) = book_equip_slot_for_tab(active_tab) {
        let wid = top_screen
            .tree
            .find(&format!("TabPage_{active_tab}_ObjSkill"))?;
        if !widget_matches_top_hit(&top_screen.tree, wid, cursor) {
            return None;
        }
        let w = top_screen.tree.widget(wid)?;
        let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
        if scissor.is_empty() || !scissor.contains(cursor) {
            return None;
        }
        let view = session.equipped_book_view(slot_idx)?;
        if view.book_skill_id == 0 || view.book_skill_level == 0 {
            return None;
        }
        let is_active = view.book_skill_id == 20
            || session
                .sim
                .world
                .skills
                .get(view.book_skill_id)
                .is_none_or(|def| def.skill_type % 100 != 3);
        return is_active.then_some(LegacyF5SkillHit {
            screen_id: top_screen.id,
            skill_id: view.book_skill_id,
            learned_level: view.book_skill_level,
        });
    }
    if active_tab != 0 {
        return None;
    }
    legacy_f5_skill_boxes(top_screen, viewport_rect)
        .into_iter()
        .find_map(|sbox| {
            if !sbox.scissor.contains(cursor)
                || !widget_matches_top_hit(&top_screen.tree, sbox.widget, cursor)
            {
                return None;
            }
            let learned_level = session
                .effective_skill_level(sbox.skill_id)
                .filter(|&lvl| lvl > 0)?;
            let is_active = sbox.skill_id == 20
                || session
                    .sim
                    .world
                    .skills
                    .get(sbox.skill_id)
                    .is_none_or(|def| def.skill_type % 100 != 3);
            is_active.then_some(LegacyF5SkillHit {
                screen_id: top_screen.id,
                skill_id: sbox.skill_id,
                learned_level: learned_level.min(u16::from(u8::MAX)) as u8,
            })
        })
}

pub(crate) fn hit_level_picker_slot(
    shell: &DawnUiShell,
    skill_ui: &SkillUiState,
    cursor: PointI,
) -> Option<(u8, RectI)> {
    let picker = skill_ui.level_picker?;
    let max_slots = picker.max_level.min(20);
    if max_slots == 0 || shell.has_modal() {
        return None;
    }
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if !viewport_rect.contains(cursor) {
        return None;
    }
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH)?;
    if !shell.accepts_input(screen.id) {
        return None;
    }
    let top_at_cursor = shell
        .screens()
        .iter()
        .rev()
        .find(|s| !shell.accepts_input(s.id) || s.tree.hit_test(cursor).is_some())?;
    if top_at_cursor.id != screen.id {
        return None;
    }
    for i in 0..max_slots {
        let name = format!("SkillBox_{i}");
        let Some(wid) = screen.tree.find(&name) else {
            continue;
        };
        if !is_widget_tree_visible(&screen.tree, wid) {
            continue;
        }
        let Some(w) = screen.tree.widget(wid) else {
            continue;
        };
        let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
        if scissor.contains(cursor) && widget_matches_top_hit(&screen.tree, wid, cursor) {
            return Some((i, w.absolute));
        }
    }
    None
}

pub(crate) fn hit_f5_skill_row(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
    learn_mode: bool,
) -> Option<(ScreenId, u16)> {
    if learn_mode {
        return None;
    }
    let (id, row) = hit_f5_row(shell, session, cursor, scroll_offset, learn_mode)?;
    session
        .effective_skill_level(row.skill_id)
        .is_some()
        .then_some((id, row.skill_id))
}

pub(crate) fn hit_f5_learn(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
    learn_mode: bool,
    active_tab: u8,
) -> Option<(ScreenId, u16)> {
    if !learn_mode {
        return None;
    }
    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if !shell.accepts_input(top_screen.id) {
        return None;
    }
    if top_screen.hash == LEGACY_F5_FRAME_HASH {
        if active_tab != 0 {
            return None;
        }
        let viewport = shell.viewport();
        let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
        return legacy_f5_learn_boxes(top_screen, viewport_rect, session, learn_mode)
            .into_iter()
            .find(|lbox| lbox.scissor.contains(cursor))
            .map(|lbox| (top_screen.id, lbox.skill_id));
    }
    if top_screen.hash != F5_SKILLS_HASH {
        return None;
    }
    let root = top_screen.tree.widget(top_screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    visible_rows(
        root.absolute,
        shell.viewport(),
        session,
        scroll_offset,
        learn_mode,
    )
    .into_iter()
    .find(|row| {
        row.learn_rect
            .is_some_and(|r| r.intersect(&row.scissor).contains(cursor))
    })
    .map(|row| (top_screen.id, row.skill_id))
}

pub(crate) fn hit_f5_info(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
    active_tab: u8,
) -> Option<(ScreenId, u16)> {
    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|screen| screen.tree.hit_test(cursor).is_some())?;
    if top_screen.hash == LEGACY_F5_FRAME_HASH && shell.accepts_input(top_screen.id) {
        if active_tab != 0 {
            return None;
        }
        let viewport = shell.viewport();
        let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
        return legacy_f5_skill_boxes(top_screen, viewport_rect)
            .into_iter()
            .find(|sbox| {
                sbox.scissor.contains(cursor)
                    && session.effective_skill_level(sbox.skill_id).is_none()
                    && session
                        .sim
                        .world
                        .skills
                        .learning_details(sbox.skill_id)
                        .is_some()
            })
            .map(|sbox| (top_screen.id, sbox.skill_id));
    }

    let (screen_id, row) = hit_f5_row(shell, session, cursor, scroll_offset, false)?;
    row.info_rect
        .is_some_and(|r| r.intersect(&row.scissor).contains(cursor))
        .then_some((screen_id, row.skill_id))
}

pub(super) fn widget_matches_top_hit(tree: &UiTree, wid: WidgetId, pt: PointI) -> bool {
    if !is_widget_tree_visible(tree, wid) {
        return false;
    }
    if tree.hit_test(pt) != Some(wid) {
        return false;
    }
    if tree
        .widget(wid)
        .is_some_and(|w| w.flags.contains(WidgetFlags::INTERACTIVE))
    {
        return tree.hit_test_interactive(pt) == Some(wid);
    }
    tree.hit_test_interactive(pt).is_none_or(|hit| hit == wid)
}

pub(super) fn top_f5_scroll_screen(shell: &DawnUiShell, cursor: PointI) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return is_f5_skills_hash(screen.hash).then_some(screen);
        }
    }
    None
}

fn book_scroll_region_contains(screen: &OpenScreen, tab: u8, cursor: PointI) -> bool {
    let mut region_widgets = vec![
        format!("TabPage_{tab}_BtnUp"),
        format!("TabPage_{tab}_BtnDown"),
        format!("TabPage_{tab}_Scroll"),
        format!("TabPage_{tab}_ListArticle"),
    ];
    for i in 0..3 {
        region_widgets.push(format!("TabPage_{tab}_ImgKeyBack_{i}"));
        region_widgets.push(format!("TabPage_{tab}_ImgKey_{i}"));
        region_widgets.push(format!("TabPage_{tab}_TxtDescrib_{i}"));
    }
    let page_clip = screen
        .tree
        .find(&format!("TabPage_{tab}"))
        .filter(|&id| is_widget_tree_visible(&screen.tree, id))
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute.intersect(&w.clip));
    let Some(page_clip) = page_clip else {
        return false;
    };
    region_widgets.iter().any(|name| {
        screen
            .tree
            .find(name)
            .and_then(|id| screen.tree.widget(id))
            .is_some_and(|w| {
                !w.absolute.is_empty() && w.absolute.intersect(&page_clip).contains(cursor)
            })
    })
}

fn apply_scroll_delta_max(scroll_offset: &mut usize, max_scroll: usize, delta_y: f32) -> bool {
    if !delta_y.is_finite() {
        return false;
    }
    let current = (*scroll_offset).min(max_scroll);
    let steps = delta_y.round() as i32;
    let delta = steps.unsigned_abs() as usize;
    *scroll_offset = if steps < 0 {
        current.saturating_add(delta).min(max_scroll)
    } else if steps > 0 {
        current.saturating_sub(delta)
    } else {
        current
    };
    true
}

pub(super) fn apply_scroll_delta(
    scroll_offset: &mut usize,
    total_skills: usize,
    delta_y: f32,
) -> bool {
    apply_scroll_delta_max(
        scroll_offset,
        total_skills.saturating_sub(MAX_VISIBLE_ROWS),
        delta_y,
    )
}

pub(crate) fn handle_f5_scroll(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    delta_y: f32,
    skill_ui: &mut SkillUiState,
    metrics: &dyn TextMetrics,
) -> bool {
    let Some(screen) = top_f5_scroll_screen(shell, cursor) else {
        return false;
    };
    if screen.hash == F5_SKILLS_HASH {
        let total = listed_skills(session).len();
        return apply_scroll_delta(&mut skill_ui.scroll_offset, total, delta_y);
    }
    if screen.hash == LEGACY_F5_FRAME_HASH
        && (skill_ui.active_tab == 2 || skill_ui.active_tab == 3)
        && book_scroll_region_contains(screen, skill_ui.active_tab, cursor)
    {
        let max_scroll = book_tab_max_scroll(screen, session, skill_ui.active_tab, metrics);
        let tab_slot = usize::from(skill_ui.active_tab - 2);
        return apply_scroll_delta_max(
            &mut skill_ui.book_scroll_offset[tab_slot],
            max_scroll,
            delta_y,
        );
    }
    false
}
