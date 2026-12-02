use std::sync::Arc;

use jx2_app::GameSession;
use jx2_ui::render::append_solid_box;
use jx2_ui::render::screen_style::{
    append_panel, push_sprite, root_art_index, HEADER, INSET, PANEL_EDGE,
};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, QuickBarHudModel,
    RectI, ScreenId, UiTextCmd, WidgetFlags, WidgetId,
};

use super::project_icons::ProjectSprites;
use crate::role_select::panel_clip_rect;

pub(crate) const F5_SKILLS_HASH: u32 = 0x4A58_3505;
pub(crate) const F5_INFO_HASH: u32 = 0x4A58_3524;

const MAX_VISIBLE_ROWS: usize = 8;
const HUD_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 0);

const F5_SKILLS_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=330\n\
Top=96\n\
Width=256\n\
Height=240\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=12\n\
Top=8\n\
Width=232\n\
Height=20\n\
Font=16\n\
Color=226,237,250\n\
$Text=LEARNED SKILLS\n";

const F5_INFO_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=190\n\
Top=170\n\
Width=420\n\
Height=260\n";

pub(crate) fn skill_layout() -> LayoutDoc {
    parse_layout(F5_SKILLS_INI, F5_SKILLS_HASH)
}

pub(crate) fn skill_info_layout() -> LayoutDoc {
    parse_layout(F5_INFO_INI, F5_INFO_HASH)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingSkillDrag {
    pub screen_id: ScreenId,
    pub local_dw_id: u32,
    pub skill_id: u16,
    pub start: PointI,
}

#[derive(Debug, Default)]
pub(crate) struct SkillUiState {
    pub scroll_offset: usize,
    pub pending_drag: Option<PendingSkillDrag>,
    pub info_target: Option<(u32, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkillRow {
    pub skill_id: u16,
    pub rect: RectI,
    pub scissor: RectI,
    pub label_rect: RectI,
    pub info_rect: Option<RectI>,
    pub label: String,
}

fn listed_skills(session: &GameSession) -> Vec<(u16, u16)> {
    let local_skills = &session.sim.world.local_skills;
    let Some(branch_ids) = session
        .sim
        .world
        .local_equip_context()
        .and_then(|local| session.sim.world.skills.branch_skill_ids(local.route))
    else {
        return local_skills.learned_levels().collect();
    };
    let mut ordered = Vec::new();
    let mut push_unique = |skill_id: u16| {
        if !ordered.iter().any(|&(id, _)| id == skill_id) {
            ordered.push((skill_id, local_skills.base_level(skill_id).unwrap_or(0)));
        }
    };
    for &skill_id in branch_ids {
        push_unique(skill_id);
    }
    if let Some(move_id) = session.sim.world.skills.common_movement_skill_id() {
        push_unique(move_id);
    }
    for (skill_id, _) in local_skills.learned_levels() {
        push_unique(skill_id);
    }
    ordered
}

pub(crate) fn visible_rows(
    root_rect: RectI,
    viewport: (i32, i32),
    session: &GameSession,
    scroll_offset: usize,
) -> Vec<SkillRow> {
    let skills = listed_skills(session);
    let max_scroll = skills.len().saturating_sub(MAX_VISIBLE_ROWS);
    let start = scroll_offset.min(max_scroll);
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));

    skills
        .into_iter()
        .skip(start)
        .take(MAX_VISIBLE_ROWS)
        .enumerate()
        .filter_map(|(idx, (skill_id, base_level))| {
            let rect = RectI::new(
                root_rect.x + 12,
                root_rect.y + 36 + (idx as i32) * 24,
                root_rect.width - 24,
                24,
            );
            let scissor = rect.intersect(&root_rect).intersect(&viewport_rect);
            if scissor.is_empty() {
                return None;
            }
            let mut label = match session.sim.world.skills.display_name(skill_id) {
                Some(name) => format!("{name} LV {base_level}"),
                None => format!("SKILL {skill_id} LV {base_level}"),
            };
            if let Some(def) = session.sim.world.skills.get(skill_id) {
                if def.max_expand_level > 0 {
                    label.push_str(&format!(" MAX {}", def.max_expand_level));
                }
            }
            let has_details = session
                .sim
                .world
                .skills
                .learning_details(skill_id)
                .is_some();
            let (label_rect, info_rect) = if has_details && rect.width >= 80 {
                (
                    RectI::new(rect.x, rect.y, rect.width - 48, rect.height),
                    Some(RectI::new(
                        rect.x + rect.width - 44,
                        rect.y,
                        44,
                        rect.height,
                    )),
                )
            } else {
                (rect, None)
            };
            Some(SkillRow {
                skill_id,
                rect,
                scissor,
                label_rect,
                info_rect,
                label,
            })
        })
        .collect()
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

pub(crate) fn local_player_dw_id(session: &GameSession) -> Option<u32> {
    let key = session.sim.world.local_player?;
    session.sim.world.get(key).map(|entity| entity.dw_id)
}

fn hit_f5_row(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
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
    visible_rows(root.absolute, shell.viewport(), session, scroll_offset)
        .into_iter()
        .find(|row| row.scissor.contains(cursor))
        .map(|row| (screen.id, row))
}

pub(crate) fn hit_f5_skill_row(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
) -> Option<(ScreenId, u16)> {
    let (id, row) = hit_f5_row(shell, session, cursor, scroll_offset)?;
    session
        .sim
        .world
        .local_skills
        .base_level(row.skill_id)
        .is_some()
        .then_some((id, row.skill_id))
}

pub(crate) fn hit_f5_info(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    scroll_offset: usize,
) -> Option<(ScreenId, u16)> {
    let (screen_id, row) = hit_f5_row(shell, session, cursor, scroll_offset)?;
    row.info_rect
        .is_some_and(|r| r.intersect(&row.scissor).contains(cursor))
        .then_some((screen_id, row.skill_id))
}

pub(crate) fn draw_f5_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    scroll_offset: usize,
    sprites: &ProjectSprites<'_>,
) {
    let Some((root_rect, panel_clip)) = panel_clip_rect(screen, viewport) else {
        return;
    };
    if root_art_index(part, screen.root).is_none() {
        let mut bg = DrawList::default();
        append_panel(&mut bg, screen.root, root_rect, panel_clip);
        part.items.splice(0..0, bg.items);
        part.stats.quads += bg.stats.quads;
    }

    let movement = session.sim.world.skills.common_movement_skill_id();
    for row in visible_rows(root_rect, viewport, session, scroll_offset) {
        append_solid_box(part, screen.root, row.rect, INSET, PANEL_EDGE, row.scissor);
        let icon = sprites.skill_icon(row.skill_id, movement == Some(row.skill_id));
        let icon_rect = RectI::new(row.rect.x + 4, row.rect.y + 2, 20, 20);
        let icon_alpha = if session
            .sim
            .world
            .local_skills
            .base_level(row.skill_id)
            .is_some()
        {
            255
        } else {
            132
        };
        push_sprite(
            part,
            screen.root,
            icon,
            icon_rect,
            [255, 255, 255, icon_alpha],
            row.scissor,
        );
        let label_rect = row.label_rect.deflate(28, 0, 2, 0);
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: screen.root,
            text: Arc::from(row.label.as_str()),
            font: 12,
            color: [240, 240, 240],
            border: None,
            rect: label_rect,
            h_align: 0,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor: label_rect.intersect(&row.scissor),
        }));
        part.stats.texts += 1;

        if let Some(info_rect) = row.info_rect {
            let info_scissor = info_rect.intersect(&row.scissor);
            if !info_scissor.is_empty() {
                append_solid_box(
                    part,
                    screen.root,
                    info_rect,
                    HEADER,
                    PANEL_EDGE,
                    info_scissor,
                );
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: screen.root,
                    text: Arc::from("Info"),
                    font: 12,
                    color: [240, 244, 250],
                    border: None,
                    rect: info_rect,
                    h_align: 1,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: info_scissor,
                }));
                part.stats.texts += 1;
            }
        }
    }
}

pub(crate) fn draw_f5_info_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    session: &GameSession,
    skill_id: u16,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }

    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return;
    }

    if root_art_index(part, screen.root).is_none() {
        let mut bg = DrawList::default();
        append_panel(&mut bg, screen.root, root.absolute, panel_clip);
        part.items.splice(0..0, bg.items);
        part.stats.quads += bg.stats.quads;
    }

    let title = session
        .sim
        .world
        .skills
        .display_name(skill_id)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("SKILL {skill_id}"));
    let title_rect = RectI::new(
        root.absolute.x + 16,
        root.absolute.y + 12,
        root.absolute.width - 32,
        20,
    );
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: screen.root,
        text: Arc::from(title.as_str()),
        font: 12,
        color: [240, 244, 250],
        border: None,
        rect: title_rect,
        h_align: 0,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor: panel_clip,
    }));
    part.stats.texts += 1;

    if let Some(body) = session.sim.world.skills.learning_details(skill_id) {
        let body_rect = RectI::new(
            root.absolute.x + 16,
            root.absolute.y + 40,
            root.absolute.width - 32,
            root.absolute.height - 56,
        );
        part.items.push(DrawItem::Text(UiTextCmd {
            widget: screen.root,
            text: Arc::from(body),
            font: 12,
            color: [240, 244, 250],
            border: None,
            rect: body_rect,
            h_align: 0,
            v_align: 0,
            multiline: true,
            row_space: 2,
            scissor: panel_clip,
        }));
        part.stats.texts += 1;
    }
}

pub(crate) fn draw_quickbar_hud(
    viewport: (i32, i32),
    session: &GameSession,
    sprites: &ProjectSprites<'_>,
) -> DrawList {
    let mut list = DrawList::default();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let rects = slot_rects(viewport.1);
    let clipped = clipped_slot_rects(viewport);

    let slot_art = sprites.quickbar_slot();
    for (rect, scissor) in rects.into_iter().zip(clipped) {
        if scissor.is_empty() {
            continue;
        }
        if let Some(key) = slot_art {
            push_sprite(&mut list, HUD_DRAW_TAG, key, rect, [255; 4], scissor);
        } else {
            append_solid_box(&mut list, HUD_DRAW_TAG, rect, INSET, PANEL_EDGE, scissor);
        }
    }

    let views = session.quickbar_page_views(0);
    let movement = session.sim.world.skills.common_movement_skill_id();
    let mut labels = DrawList::default();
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
        let skill_id = if entry.entry_type == 4 {
            u16::try_from(entry.entry_id).ok()
        } else {
            None
        };
        let (label_rect, align) = if let Some(skill_id) = skill_id {
            let key = sprites.skill_icon(skill_id, movement == Some(skill_id));
            push_sprite(
                &mut list,
                HUD_DRAW_TAG,
                key,
                rect.deflate(5, 5, 5, 5),
                [255; 4],
                scissor,
            );
            (rect.deflate(2, 0, 3, 2), 2)
        } else {
            (rect, 1)
        };
        labels.items.push(DrawItem::Text(UiTextCmd {
            widget: HUD_DRAW_TAG,
            text: Arc::from(entry.entry_id.to_string()),
            font: 12,
            color: [255, 255, 255],
            border: Some([0, 0, 0]),
            rect: label_rect,
            h_align: align,
            v_align: align,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        labels.stats.texts += 1;
    }

    let model = QuickBarHudModel {
        slot_rects: rects,
        widget: HUD_DRAW_TAG,
    };
    for quad in model.build_cooldown_quads(&views, viewport_rect) {
        list.items.push(DrawItem::Quad(quad));
        list.stats.quads += 1;
    }

    list.extend(labels);
    list
}

fn is_f5_scroll_target(shell: &DawnUiShell, cursor: PointI) -> bool {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return screen.hash == F5_SKILLS_HASH;
        }
    }
    false
}

fn apply_scroll_delta(scroll_offset: &mut usize, total_skills: usize, delta_y: f32) -> bool {
    if !delta_y.is_finite() {
        return false;
    }
    let max_scroll = total_skills.saturating_sub(MAX_VISIBLE_ROWS);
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

pub(crate) fn handle_f5_scroll(
    shell: &DawnUiShell,
    session: &GameSession,
    cursor: PointI,
    delta_y: f32,
    scroll_offset: &mut usize,
) -> bool {
    if !is_f5_scroll_target(shell, cursor) {
        return false;
    }
    let total = listed_skills(session).len();
    apply_scroll_delta(scroll_offset, total, delta_y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;

    const OVERLAY_HASH: u32 = 0x4A58_9901;
    const MODAL_HASH: u32 = 0x4A58_9902;

    fn make_shell(extra_docs: Vec<LayoutDoc>, viewport: (i32, i32)) -> DawnUiShell {
        let mut docs = vec![skill_layout()];
        docs.extend(extra_docs);
        DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            viewport,
            Box::new(MemoryClipboard::default()),
        )
    }

    #[test]
    fn scroll_delta_clamps_before_upward_scroll_and_handles_extreme_deltas() {
        let mut offset = 4;
        assert!(apply_scroll_delta(&mut offset, 9, 1.0));
        assert_eq!(offset, 0);

        let mut offset = 0;
        assert!(apply_scroll_delta(&mut offset, 12, -1e12));
        assert_eq!(offset, 4);

        assert!(!apply_scroll_delta(&mut offset, 12, f32::NEG_INFINITY));
        assert!(!apply_scroll_delta(&mut offset, 12, f32::NAN));
        assert_eq!(offset, 4);
    }

    #[test]
    fn f5_scroll_target_respects_penetrable_overlap_and_modal_floor() {
        let overlay = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=340\nTop=110\nWidth=100\nHeight=100\n",
            OVERLAY_HASH,
        );
        let penetrable_hash: u32 = 0x4A58_9903;
        let penetrable = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=340\nTop=110\nWidth=100\nHeight=100\nPenetrable=1\n",
            penetrable_hash,
        );
        let modal = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=10\nTop=10\nWidth=60\nHeight=60\n",
            MODAL_HASH,
        );

        let mut shell = make_shell(vec![overlay, penetrable, modal], (800, 600));
        assert!(shell.open(F5_SKILLS_HASH));
        assert!(is_f5_scroll_target(&shell, PointI::new(360, 138)));

        // Non-modal window overlapping the cursor blocks F5 beneath it.
        assert!(shell.open(OVERLAY_HASH));
        assert!(!is_f5_scroll_target(&shell, PointI::new(360, 138)));
        assert!(is_f5_scroll_target(&shell, PointI::new(500, 138)));

        // Penetrable overlay lets hit-testing fall through to F5 beneath.
        let overlay_id = shell
            .screens()
            .iter()
            .find(|s| s.hash == OVERLAY_HASH)
            .unwrap()
            .id;
        assert!(shell.close(overlay_id).is_some());
        assert!(shell.open(penetrable_hash));
        assert!(is_f5_scroll_target(&shell, PointI::new(360, 138)));

        // Modal above F5 blocks F5 even outside the modal bounds.
        assert!(shell.open_modal(MODAL_HASH));
        assert!(!is_f5_scroll_target(&shell, PointI::new(500, 138)));
    }
}
