use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::format_skill_tooltip_with_context;
use jx2_text::layout::{layout, LayoutOptions, WrapMode};
use jx2_text::{RichText, TextContext};
use jx2_ui::render::append_solid_box;
use jx2_ui::widgets::tooltip::{
    measure_tooltip_size, place_tooltip, TOOLTIP_PADDING_X, TOOLTIP_PADDING_Y,
};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{DawnUiShell, DrawItem, DrawList, PointI, RectI, UiTextCmd};
use jx2_vfs::VirtualFileSystem;

use super::f5_book::{book_equip_slot_for_tab, MetricsTextMeasurer};
use super::f5_hit::widget_matches_top_hit;
use super::f5_panel::legacy_f5_skill_boxes;
use super::quickbar::legacy_quickbar_slot_rects;
use super::{
    hit_level_picker_slot, is_widget_tree_visible, SkillHoverTarget, SkillUiState, HUD_DRAW_TAG,
    LEGACY_F5_FRAME_HASH, LEGACY_QUICKBAR_HASH, LEGACY_SELECT_SKILL_LEVEL_HASH,
    LEGACY_SKILL_BAR_HASH,
};

pub(crate) fn resolve_hovered_skill(
    shell: &DawnUiShell,
    session: &GameSession,
    skill_ui: &SkillUiState,
    logical_pt: PointI,
) -> Option<SkillHoverTarget> {
    if shell.has_modal() {
        return None;
    }
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if !viewport_rect.contains(logical_pt) {
        return None;
    }

    // 1. KUiSkillTree selector popup (top-most when open).
    if let Some((window_rect, cells)) = skill_ui.selector.layout_cells(session, viewport) {
        if let Some(cell) = cells
            .into_iter()
            .find(|c| c.rect.intersect(&viewport_rect).contains(logical_pt))
        {
            return Some(SkillHoverTarget {
                skill_id: cell.skill_id,
                level: cell.level,
                show_next_level: false,
                anchor_rect: cell.rect,
            });
        }
        if window_rect.intersect(&viewport_rect).contains(logical_pt) {
            return None;
        }
    }

    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| !shell.accepts_input(s.id) || s.tree.hit_test(logical_pt).is_some())?;
    if !shell.accepts_input(top_screen.id) {
        return None;
    }

    // 1b. KUiSelectSkillLevel popup (`0xbf2403f6`) SkillBox_0..19.
    if let Some(picker) = skill_ui.level_picker {
        if top_screen.hash == LEGACY_SELECT_SKILL_LEVEL_HASH {
            if let Some((slot_idx, box_rect)) = hit_level_picker_slot(shell, skill_ui, logical_pt) {
                return Some(SkillHoverTarget {
                    skill_id: picker.skill_id,
                    level: slot_idx + 1,
                    show_next_level: false,
                    anchor_rect: box_rect,
                });
            }
            return None;
        }
    }

    // 2. F5 (LEGACY_F5_FRAME_HASH) visible SkillBox_* / SkillBox_Jump or Tab 2/3 ObjSkill.
    if top_screen.hash == LEGACY_F5_FRAME_HASH {
        if let Some(slot_idx) = book_equip_slot_for_tab(skill_ui.active_tab) {
            let wid = top_screen
                .tree
                .find(&format!("TabPage_{}_ObjSkill", skill_ui.active_tab))?;
            if !widget_matches_top_hit(&top_screen.tree, wid, logical_pt) {
                return None;
            }
            let w = top_screen.tree.widget(wid)?;
            let scissor = w.absolute.intersect(&w.clip).intersect(&viewport_rect);
            if scissor.is_empty() || !scissor.contains(logical_pt) {
                return None;
            }
            let view = session
                .equipped_book_view(slot_idx)
                .filter(|v| v.book_skill_id > 0)?;
            return Some(SkillHoverTarget {
                skill_id: view.book_skill_id,
                level: view.book_skill_level,
                show_next_level: false,
                anchor_rect: w.absolute,
            });
        }
        if skill_ui.active_tab != 0 {
            return None;
        }
        let sbox = legacy_f5_skill_boxes(top_screen, viewport_rect)
            .into_iter()
            .find(|b| {
                b.scissor.contains(logical_pt)
                    && widget_matches_top_hit(&top_screen.tree, b.widget, logical_pt)
            })?;
        let level = session
            .effective_skill_level(sbox.skill_id)
            .unwrap_or(0)
            .min(u16::from(u8::MAX)) as u8;
        return Some(SkillHoverTarget {
            skill_id: sbox.skill_id,
            level,
            show_next_level: true,
            anchor_rect: sbox.rect,
        });
    }

    // 3. QuickBar (LEGACY_QUICKBAR_HASH) slots where entry_type == 4.
    if top_screen.hash == LEGACY_QUICKBAR_HASH {
        if !is_widget_tree_visible(&top_screen.tree, top_screen.root) {
            return None;
        }
        let rects = legacy_quickbar_slot_rects(top_screen, viewport)?;
        let col = rects.iter().position(|rect| {
            let clipped = rect.intersect(&viewport_rect);
            !clipped.is_empty() && clipped.contains(logical_pt)
        })?;
        let views = session.quickbar_page_views(skill_ui.quickbar_page);
        let entry = views
            .into_iter()
            .find(|v| usize::from(v.col) == col)
            .and_then(|v| v.entry)
            .filter(|e| e.entry_type == 4)?;
        let skill_id = u16::try_from(entry.entry_id).ok().filter(|&id| id > 0)?;
        let base_level = session
            .effective_skill_level(skill_id)
            .unwrap_or(0)
            .min(u16::from(u8::MAX)) as u8;
        let level = if entry.sub_param > 0 {
            entry.sub_param
        } else {
            base_level
        };
        return Some(SkillHoverTarget {
            skill_id,
            level,
            show_next_level: false,
            anchor_rect: rects[col],
        });
    }

    // 4. KUiSkillBar (LEGACY_SKILL_BAR_HASH) ImediaLeftSkill / ImediaRightSkill.
    if top_screen.hash == LEGACY_SKILL_BAR_HASH {
        for (slot_name, selected) in [
            ("ImediaLeftSkill", session.left_skill),
            ("ImediaRightSkill", session.right_skill),
        ] {
            let Some((skill_id, chosen_level)) = selected else {
                continue;
            };
            let Some(wid) = top_screen.tree.find(slot_name) else {
                continue;
            };
            if !widget_matches_top_hit(&top_screen.tree, wid, logical_pt) {
                continue;
            }
            let Some(widget) = top_screen.tree.widget(wid) else {
                continue;
            };
            let scissor = widget
                .absolute
                .intersect(&widget.clip)
                .intersect(&viewport_rect);
            if !scissor.is_empty() && scissor.contains(logical_pt) {
                let base_level = session
                    .effective_skill_level(skill_id)
                    .unwrap_or(0)
                    .min(u16::from(u8::MAX)) as u8;
                let level = if chosen_level > 0 {
                    chosen_level
                } else {
                    base_level
                };
                return Some(SkillHoverTarget {
                    skill_id,
                    level,
                    show_next_level: false,
                    anchor_rect: widget.absolute,
                });
            }
        }
    }

    None
}

const MIN_SKILL_TOOLTIP_WIDTH: i32 = 156;
const MAX_SKILL_TOOLTIP_WIDTH: i32 = 300;
const SKILL_TOOLTIP_PAD_X: i32 = 6;
const SKILL_TOOLTIP_ROW_SPACE: i32 = 1;

fn measure_wrapped_tooltip_size(
    text: &str,
    font: u16,
    max_box_width: i32,
    metrics: &dyn TextMetrics,
) -> (i32, i32) {
    let raw_size = measure_tooltip_size(text, font, metrics);
    let max_w = max_box_width.max(1);
    let min_w = MIN_SKILL_TOOLTIP_WIDTH.min(max_w);
    let padded_raw_w = raw_size.0 + (SKILL_TOOLTIP_PAD_X - TOOLTIP_PADDING_X) * 2;
    let clamped_w = padded_raw_w.min(max_w).max(min_w).max(1);
    let max_text_w = (clamped_w - SKILL_TOOLTIP_PAD_X * 2).max(1) as f32;
    let rich = RichText::parse(text, &TextContext::default());
    let measurer = MetricsTextMeasurer { metrics, font };
    let laid_out = layout(
        &rich,
        &measurer,
        &LayoutOptions {
            max_width: Some(max_text_w),
            word_wrap: true,
            wrap_mode: WrapMode::Pixels,
            row_space: SKILL_TOOLTIP_ROW_SPACE as f32,
            ..LayoutOptions::default()
        },
    );
    let lines = laid_out.lines.len().max(1) as i32;
    let line_height = i32::from(font.max(1)) + SKILL_TOOLTIP_ROW_SPACE;
    (clamped_w, lines * line_height + TOOLTIP_PADDING_Y * 2)
}

fn draw_rich_text_tooltip_box(
    tooltip_text: &str,
    cursor: PointI,
    viewport: (i32, i32),
    part: &mut DrawList,
    metrics: &dyn TextMetrics,
) {
    const TOOLTIP_FONT: u16 = 12;
    if tooltip_text.trim().is_empty() {
        return;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let wrapped_size = measure_wrapped_tooltip_size(
        tooltip_text,
        TOOLTIP_FONT,
        MAX_SKILL_TOOLTIP_WIDTH.min(viewport_rect.width),
        metrics,
    );
    let clamped_size = (
        wrapped_size.0.min(viewport_rect.width).max(1),
        wrapped_size.1.min(viewport_rect.height).max(1),
    );
    let rect = place_tooltip(cursor, clamped_size, viewport_rect);
    let scissor = rect.intersect(&viewport_rect);
    if scissor.is_empty() {
        return;
    }

    append_solid_box(
        part,
        HUD_DRAW_TAG,
        rect,
        [18, 20, 28, 235],
        [130, 140, 160, 255],
        scissor,
    );

    let text_rect = rect.deflate(
        SKILL_TOOLTIP_PAD_X,
        TOOLTIP_PADDING_Y,
        SKILL_TOOLTIP_PAD_X,
        TOOLTIP_PADDING_Y,
    );
    let text_clip = text_rect.intersect(&scissor);
    if text_clip.is_empty() {
        return;
    }

    part.items.push(DrawItem::Text(UiTextCmd {
        widget: HUD_DRAW_TAG,
        text: Arc::from(tooltip_text),
        font: TOOLTIP_FONT,
        color: [235, 235, 235],
        border: None,
        rect: text_rect,
        h_align: 0,
        v_align: 0,
        multiline: true,
        row_space: SKILL_TOOLTIP_ROW_SPACE,
        scissor: text_clip,
    }));
    part.stats.texts += 1;
}

/// Renders the `KMouseOver`-style unclipped rich-text tooltip when hovering a book appendix description.
pub(crate) fn draw_book_appendix_tooltip_overlay(
    description: &str,
    cursor: PointI,
    viewport: (i32, i32),
    part: &mut DrawList,
    metrics: &dyn TextMetrics,
) {
    draw_rich_text_tooltip_box(description, cursor, viewport, part, metrics);
}

/// Renders the rich-text skill hover tooltip above HUDs when a skill slot is hovered.
pub(crate) fn draw_skill_tooltip_overlay(
    session: &GameSession,
    vfs: Option<&VirtualFileSystem>,
    hovered: SkillHoverTarget,
    cursor: PointI,
    viewport: (i32, i32),
    part: &mut DrawList,
    metrics: &dyn TextMetrics,
) {
    let skills = &session.sim.world.skills;
    let max_level = skills.get(hovered.skill_id).map_or(0, |d| d.max_level);
    let Some(tooltip_text) = format_skill_tooltip_with_context(
        skills,
        vfs,
        hovered.skill_id,
        hovered.level,
        max_level,
        hovered.show_next_level,
        &session.local_skill_tooltip_context(),
    ) else {
        return;
    };
    draw_rich_text_tooltip_box(&tooltip_text, cursor, viewport, part, metrics);
}
