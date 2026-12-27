use std::sync::Arc;

use jx2_app::GameSession;
use jx2_render::{IsometricCamera, WorldMpsCoord};
use jx2_ui::render::append_solid_box;
use jx2_ui::{DrawItem, DrawList, RectI, SpriteKey, UiQuad, UiTextCmd, WidgetId};
use jx2_world::{
    build_overhead_with_offset, CombatFeedbackDescriptor, HealthBarDescriptor, NpcQuestMarker,
    OverheadOverlayDescriptor, OverheadTextKind, RenderFrame,
};

use crate::world_picking::WorldHoverTarget;

pub const QUEST_MARKER_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 5);
pub const CHAT_BUBBLE_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 8);
pub const HP_BAR_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 11);
pub const NAMEPLATE_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 12);
pub const STALL_BANNER_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 13);
pub const COMBAT_FEEDBACK_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 14);
pub const GROUND_OBJECT_LABEL_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 15);
pub const HOVER_SELECT_RING_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 16);

/// Returns `true` when `widget` is a synthetic world-overhead tag emitted ahead of 2D HUD panels.
#[must_use]
pub const fn is_world_overlay_widget(widget: WidgetId) -> bool {
    matches!(
        widget,
        QUEST_MARKER_DRAW_TAG
            | CHAT_BUBBLE_DRAW_TAG
            | HP_BAR_DRAW_TAG
            | NAMEPLATE_DRAW_TAG
            | STALL_BANNER_DRAW_TAG
            | COMBAT_FEEDBACK_DRAW_TAG
            | GROUND_OBJECT_LABEL_DRAW_TAG
            | HOVER_SELECT_RING_DRAW_TAG
    )
}

const GROUND_MONEY_COLOR: [u8; 3] = [245, 205, 80];
const GROUND_ITEM_COLOR: [u8; 3] = [255, 240, 170];
const GROUND_OTHER_COLOR: [u8; 3] = [220, 220, 220];

const STALL_BANNER_BG: [u8; 4] = [48, 34, 12, 224];
const STALL_BANNER_BORDER: [u8; 4] = [218, 174, 68, 240];

#[derive(Clone, Copy, PartialEq, Eq)]
enum OverlayPass {
    UnclippedQuads,
    UnclippedTexts,
    ClippedBoxes,
}

struct EntityOverlayCtx<'a> {
    viewport_rect: RectI,
    camera: &'a IsometricCamera,
    session: &'a GameSession,
    hovered: Option<WorldHoverTarget>,
    selected_dw_id: Option<u32>,
}

/// Emits world overhead overlays (ground object labels, hover/selection rings,
/// HP bars, name/tong/title lines, stall banners, quest markers, chat bubbles,
/// and floating combat feedback) into `draw_list` before 2D HUD screens.
pub fn emit_world_overhead_overlays(
    draw_list: &mut DrawList,
    viewport: (i32, i32),
    camera: &IsometricCamera,
    session: &GameSession,
    frame: Option<&RenderFrame>,
    hovered: Option<WorldHoverTarget>,
) {
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));

    let fallback_overlays: Vec<OverheadOverlayDescriptor>;
    let overlays: &[OverheadOverlayDescriptor] = match frame {
        Some(render_frame) => &render_frame.overlays,
        None => {
            let mut built: Vec<OverheadOverlayDescriptor> = session
                .sim
                .world
                .active_entities()
                .into_iter()
                .filter_map(|(key, entity)| {
                    let offset = session.reconciler.offset(entity.dw_id);
                    build_overhead_with_offset(
                        &session.sim.world,
                        key,
                        camera,
                        &session.sim.palette,
                        &session.sim.overhead_options,
                        offset,
                    )
                })
                .collect();
            built.sort_by_key(|o| o.entity_id);
            fallback_overlays = built;
            &fallback_overlays
        }
    };

    let selected_dw_id = session
        .sim
        .overhead_options
        .selected_target
        .or_else(|| session.sim.world.selected_entity())
        .and_then(|key| session.sim.world.get(key))
        .map(|entity| entity.dw_id);

    let ctx = EntityOverlayCtx {
        viewport_rect,
        camera,
        session,
        hovered,
        selected_dw_id,
    };

    // Pass 1: unclipped SpriteAtlas quads sharing `viewport_rect` scissor.
    emit_ground_object_labels(
        draw_list,
        viewport_rect,
        camera,
        session,
        frame,
        hovered,
        OverlayPass::UnclippedQuads,
    );
    for overlay in overlays {
        emit_entity_overlay(draw_list, &ctx, overlay, OverlayPass::UnclippedQuads);
    }

    // Pass 2: unclipped GlyphAtlas texts sharing `viewport_rect` scissor.
    emit_ground_object_labels(
        draw_list,
        viewport_rect,
        camera,
        session,
        frame,
        hovered,
        OverlayPass::UnclippedTexts,
    );
    for overlay in overlays {
        emit_entity_overlay(draw_list, &ctx, overlay, OverlayPass::UnclippedTexts);
    }
    if let Some(render_frame) = frame {
        for feedback in &render_frame.combat_feedback {
            emit_combat_feedback(draw_list, viewport_rect, camera, feedback);
        }
    }

    // Clipped tail: stall banners and chat bubbles keep per-box tight scissors.
    for overlay in overlays {
        emit_entity_overlay(draw_list, &ctx, overlay, OverlayPass::ClippedBoxes);
    }
}

fn emit_ground_object_labels(
    draw_list: &mut DrawList,
    viewport_rect: RectI,
    camera: &IsometricCamera,
    session: &GameSession,
    frame: Option<&RenderFrame>,
    hovered: Option<WorldHoverTarget>,
    pass: OverlayPass,
) {
    if pass == OverlayPass::ClippedBoxes {
        return;
    }

    let fallback: Vec<(u32, u8, i32, i32, String)>;
    let items: Vec<(u32, u8, i32, i32, &str)> = match frame {
        Some(render_frame) => render_frame
            .ground_objects
            .iter()
            .map(|d| (d.obj_id, d.kind, d.mps_x, d.mps_y, d.label.as_str()))
            .collect(),
        None => {
            let mut objs: Vec<_> = session.sim.world.ground_objects.iter().collect();
            objs.sort_by_key(|obj| obj.obj_id);
            fallback = objs
                .into_iter()
                .map(|o| (o.obj_id, o.kind, o.mps_x, o.mps_y, o.formatted_label()))
                .collect();
            fallback
                .iter()
                .map(|(id, k, x, y, l)| (*id, *k, *x, *y, l.as_str()))
                .collect()
        }
    };

    for (obj_id, kind, mps_x, mps_y, formatted) in items {
        let label = if !formatted.is_empty() {
            formatted
        } else if kind == 3 {
            "Money"
        } else if kind == 2 {
            "Item"
        } else {
            continue;
        };

        let screen = camera.world_to_screen(WorldMpsCoord::new(mps_x, mps_y, 0));
        let cx = screen.x.round() as i32;
        let cy = screen.y.round() as i32;
        let width = (label.chars().count().max(4) as i32 * 7) + 12;
        let height = 16;
        let rect = RectI::new(cx - width / 2, cy - height - 4, width, height);
        if rect.intersect(&viewport_rect).is_empty() {
            continue;
        }

        let is_hovered = hovered == Some(WorldHoverTarget::GroundObject(obj_id));
        match pass {
            OverlayPass::UnclippedQuads => {
                let (bg_tint, border_tint) = if is_hovered {
                    ([36, 30, 14, 215], [255, 224, 112, 240])
                } else {
                    ([12, 14, 18, 168], [96, 88, 60, 180])
                };
                append_solid_box(
                    draw_list,
                    GROUND_OBJECT_LABEL_DRAW_TAG,
                    rect,
                    bg_tint,
                    border_tint,
                    viewport_rect,
                );
            }
            OverlayPass::UnclippedTexts => {
                let base_color = match kind {
                    3 => GROUND_MONEY_COLOR,
                    2 => GROUND_ITEM_COLOR,
                    _ => GROUND_OTHER_COLOR,
                };
                let text_color = if is_hovered {
                    brighten_rgb(base_color, 40)
                } else {
                    base_color
                };
                draw_list.items.push(DrawItem::Text(UiTextCmd {
                    widget: GROUND_OBJECT_LABEL_DRAW_TAG,
                    text: Arc::from(label),
                    font: 12,
                    color: text_color,
                    border: Some([12, 10, 6]),
                    rect,
                    h_align: 1,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: viewport_rect,
                }));
                draw_list.stats.texts += 1;
            }
            OverlayPass::ClippedBoxes => {}
        }
    }
}

fn emit_entity_overlay(
    draw_list: &mut DrawList,
    ctx: &EntityOverlayCtx<'_>,
    overlay: &OverheadOverlayDescriptor,
    pass: OverlayPass,
) {
    let viewport_rect = ctx.viewport_rect;
    match pass {
        OverlayPass::UnclippedQuads => {
            let is_hovered = ctx.hovered == Some(WorldHoverTarget::Entity(overlay.entity_id));
            let is_selected = ctx.selected_dw_id == Some(overlay.entity_id);
            if is_hovered || is_selected {
                let foot_z = ctx
                    .session
                    .sim
                    .world
                    .get_by_dw_id(overlay.entity_id)
                    .and_then(|key| ctx.session.sim.world.get(key))
                    .map_or(overlay.base_world.z, |entity| entity.map_z);
                let foot_screen = ctx.camera.world_to_screen(WorldMpsCoord::new(
                    overlay.base_world.x,
                    overlay.base_world.y,
                    foot_z,
                ));
                let fx = foot_screen.x.round() as i32;
                let fy = foot_screen.y.round() as i32;
                let ring_rect = RectI::new(fx - 18, fy - 5, 36, 10);
                if !ring_rect.intersect(&viewport_rect).is_empty() {
                    let (bg, border) = if is_selected {
                        ([255, 224, 96, 48], [255, 224, 96, 196])
                    } else {
                        ([220, 240, 255, 36], [220, 240, 255, 168])
                    };
                    append_solid_box(
                        draw_list,
                        HOVER_SELECT_RING_DRAW_TAG,
                        ring_rect,
                        bg,
                        border,
                        viewport_rect,
                    );
                }
            }

            if let Some(hp) = overlay.health_bar {
                emit_health_bar(draw_list, viewport_rect, hp);
            }

            if let Some(qm) = overlay.quest_marker {
                let cx = qm.screen.x.round() as i32;
                let cy = qm.screen.y.round() as i32;
                let rect = RectI::new(cx - 9, cy - 18, 18, 18);
                let visible = rect.intersect(&viewport_rect);
                if !visible.is_empty() {
                    let badge_tint = match qm.marker {
                        NpcQuestMarker::Accept => [224, 176, 36, 228],
                        NpcQuestMarker::TurnIn => [242, 148, 28, 236],
                    };
                    draw_list.items.push(DrawItem::Quad(UiQuad {
                        widget: QUEST_MARKER_DRAW_TAG,
                        key: SpriteKey::SOLID,
                        dst: visible,
                        tint: badge_tint,
                        scissor: viewport_rect,
                        stretch: true,
                        src: None,
                    }));
                    draw_list.stats.quads += 1;
                }
            }
        }
        OverlayPass::UnclippedTexts => {
            for line in &overlay.lines {
                if line.text.is_empty() {
                    continue;
                }
                match line.kind {
                    OverheadTextKind::PrimaryName
                    | OverheadTextKind::Kind13Master
                    | OverheadTextKind::Tong
                    | OverheadTextKind::CustomTitle => {
                        let est_w = ((line.text.chars().count().max(4) as i32)
                            * i32::from(line.font_size))
                        .max(48);
                        let est_h = i32::from(line.font_size) + 4;
                        let cx = line.screen.x.round() as i32;
                        let cy = line.screen.y.round() as i32;
                        let rect = RectI::new(cx - est_w / 2, cy - est_h, est_w, est_h);
                        if !rect.intersect(&viewport_rect).is_empty() {
                            draw_list.items.push(DrawItem::Text(UiTextCmd {
                                widget: NAMEPLATE_DRAW_TAG,
                                text: Arc::from(line.text.as_str()),
                                font: line.font_size,
                                color: unpack_rgb(line.color_argb),
                                border: Some([12, 12, 12]),
                                rect,
                                h_align: 1,
                                v_align: 1,
                                multiline: false,
                                row_space: 0,
                                scissor: viewport_rect,
                            }));
                            draw_list.stats.texts += 1;
                        }
                    }
                    OverheadTextKind::StallBanner => {}
                }
            }

            if let Some(qm) = overlay.quest_marker {
                let cx = qm.screen.x.round() as i32;
                let cy = qm.screen.y.round() as i32;
                let rect = RectI::new(cx - 9, cy - 18, 18, 18);
                if !rect.intersect(&viewport_rect).is_empty() {
                    let (label, text_color) = match qm.marker {
                        NpcQuestMarker::Accept => ("!", [255, 248, 160]),
                        NpcQuestMarker::TurnIn => ("?", [255, 236, 96]),
                    };
                    draw_list.items.push(DrawItem::Text(UiTextCmd {
                        widget: QUEST_MARKER_DRAW_TAG,
                        text: Arc::from(label),
                        font: 14,
                        color: text_color,
                        border: Some([28, 20, 8]),
                        rect,
                        h_align: 1,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor: viewport_rect,
                    }));
                    draw_list.stats.texts += 1;
                }
            }
        }
        OverlayPass::ClippedBoxes => {
            for line in &overlay.lines {
                if line.text.is_empty() || !matches!(line.kind, OverheadTextKind::StallBanner) {
                    continue;
                }
                // Share exact geometry with `StallBannerHitBox` (`pick_world_stall_banner`).
                let rect = if let Some(hb) = overlay.stall_banner_hit {
                    RectI::new(hb.left, hb.top, hb.right - hb.left, hb.bottom - hb.top)
                } else {
                    let width = (line.text.chars().count().max(4) as i32 * 7) + 16;
                    let height = 18;
                    let cx = line.screen.x.round() as i32;
                    let cy = line.screen.y.round() as i32;
                    RectI::new(cx - width / 2, cy - height / 2, width, height)
                };
                let scissor = rect.intersect(&viewport_rect);
                if !scissor.is_empty() {
                    append_solid_box(
                        draw_list,
                        STALL_BANNER_DRAW_TAG,
                        rect,
                        STALL_BANNER_BG,
                        STALL_BANNER_BORDER,
                        scissor,
                    );
                    draw_list.items.push(DrawItem::Text(UiTextCmd {
                        widget: STALL_BANNER_DRAW_TAG,
                        text: Arc::from(line.text.as_str()),
                        font: line.font_size,
                        color: unpack_rgb(line.color_argb),
                        border: Some([20, 14, 4]),
                        rect,
                        h_align: 1,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor,
                    }));
                    draw_list.stats.texts += 1;
                }
            }

            if let Some(bubble) = &overlay.chat_bubble {
                let cx = bubble.screen.x.round() as i32;
                let cy = bubble.screen.y.round() as i32;
                let w = bubble.width_px as i32;
                let h = bubble.height_px as i32;
                let rect = RectI::new(cx - w / 2, cy - h, w, h);
                let scissor = rect.intersect(&viewport_rect);
                if !scissor.is_empty() {
                    append_solid_box(
                        draw_list,
                        CHAT_BUBBLE_DRAW_TAG,
                        rect,
                        [12, 16, 20, 190],
                        [96, 108, 128, 220],
                        scissor,
                    );
                    for (row_idx, line) in bubble.lines.iter().enumerate() {
                        let row_rect =
                            RectI::new(rect.x, rect.y + 3 + (row_idx as i32) * 13, rect.width, 13);
                        let row_clip = row_rect.intersect(&scissor);
                        if row_clip.is_empty() {
                            continue;
                        }
                        draw_list.items.push(DrawItem::Text(UiTextCmd {
                            widget: CHAT_BUBBLE_DRAW_TAG,
                            text: Arc::from(line.as_str()),
                            font: 12,
                            color: [255, 255, 255],
                            border: None,
                            rect: row_rect,
                            h_align: 1,
                            v_align: 1,
                            multiline: false,
                            row_space: 0,
                            scissor: row_clip,
                        }));
                        draw_list.stats.texts += 1;
                    }
                }
            }
        }
    }
}

fn emit_health_bar(draw_list: &mut DrawList, viewport_rect: RectI, hp: HealthBarDescriptor) {
    let w = hp.width as i32;
    let h = hp.height as i32;
    let cx = hp.screen.x.round() as i32;
    let cy = hp.screen.y.round() as i32;
    let x0 = cx - w / 2;
    let y0 = cy - h;
    let bar_rect = RectI::new(x0, y0, w, h);
    if bar_rect.intersect(&viewport_rect).is_empty() {
        return;
    }
    let fill_w = (hp.fill_width as i32).clamp(0, w);
    if fill_w > 0 {
        let fill_rect = RectI::new(x0, y0, fill_w, h);
        if !fill_rect.intersect(&viewport_rect).is_empty() {
            draw_list.items.push(DrawItem::Quad(UiQuad {
                widget: HP_BAR_DRAW_TAG,
                key: SpriteKey::SOLID,
                dst: fill_rect,
                tint: unpack_rgba(hp.colors.fill_argb),
                scissor: viewport_rect,
                stretch: true,
                src: None,
            }));
            draw_list.stats.quads += 1;
        }
    }
    if fill_w < w {
        let empty_rect = RectI::new(x0 + fill_w, y0, w - fill_w, h);
        if !empty_rect.intersect(&viewport_rect).is_empty() {
            let mut empty_tint = unpack_rgba(hp.colors.empty_argb);
            // See docs/evidence/overhead-health-bar-style-parity.md
            empty_tint[3] = 160;
            draw_list.items.push(DrawItem::Quad(UiQuad {
                widget: HP_BAR_DRAW_TAG,
                key: SpriteKey::SOLID,
                dst: empty_rect,
                tint: empty_tint,
                scissor: viewport_rect,
                stretch: true,
                src: None,
            }));
            draw_list.stats.quads += 1;
        }
    }
}

fn emit_combat_feedback(
    draw_list: &mut DrawList,
    viewport_rect: RectI,
    camera: &IsometricCamera,
    feedback: &CombatFeedbackDescriptor,
) {
    let base_screen = camera.world_to_screen(WorldMpsCoord::new(
        feedback.world_mps.0,
        feedback.world_mps.1,
        0,
    ));
    let lifetime = feedback
        .blood_config
        .map(|c| c.time)
        .filter(|&t| t > 0)
        .unwrap_or_else(|| feedback_lifetime_ticks(feedback.kind));
    let elapsed = lifetime.saturating_sub(feedback.remaining_ticks).max(0);
    let rise_px = match feedback.blood_config {
        Some(cfg) => {
            let dir_sign = if cfg.dir < 0 { -1 } else { 1 };
            (-cfg.h_offset).saturating_add(dir_sign * elapsed.min(lifetime) * cfg.speed.max(1))
        }
        None => 48 + (elapsed.min(lifetime) * 32) / lifetime.max(1),
    };

    let (text, color, font) = format_combat_feedback(feedback.kind, feedback.amount);
    let width = ((text.chars().count().max(3) as i32) * i32::from(font)).max(40);
    let height = i32::from(font) + 4;
    let cx = (base_screen.x.round() as i32)
        .saturating_add(feedback.horizontal_offset)
        .saturating_add(feedback.blood_config.map_or(0, |c| c.x_offset));
    let cy = (base_screen.y.round() as i32).saturating_sub(rise_px);
    let rect = RectI::new(cx - width / 2, cy - height / 2, width, height);
    if rect.intersect(&viewport_rect).is_empty() {
        return;
    }

    draw_list.items.push(DrawItem::Text(UiTextCmd {
        widget: COMBAT_FEEDBACK_DRAW_TAG,
        text: Arc::from(text.as_str()),
        font,
        color,
        border: Some([16, 12, 8]),
        rect,
        h_align: 1,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor: viewport_rect,
    }));
    draw_list.stats.texts += 1;
}

fn feedback_lifetime_ticks(kind: u8) -> i32 {
    jx2_combat::feedback::lifetime_ticks(kind)
}

fn format_combat_feedback(kind: u8, amount: i32) -> (String, [u8; 3], u16) {
    match kind {
        0 => (format!("-{amount}"), [255, 64, 64], 14),
        1 => (format!("+{amount}"), [80, 240, 96], 14),
        2 => (format!("-{amount}"), [248, 248, 248], 14),
        3 => (format!("{amount}!"), [255, 224, 64], 16),
        4 => (format!("+{amount}"), [96, 184, 255], 14),
        5 => (format!("EXP +{amount}"), [255, 212, 72], 14),
        6 => ("Né".to_string(), [255, 64, 64], 14),
        7 => ("Né".to_string(), [248, 248, 248], 14),
        8 => ("Đỡ".to_string(), [255, 64, 64], 14),
        9 => ("Đỡ".to_string(), [248, 248, 248], 14),
        _ if amount == 0 => ("MISS".to_string(), [220, 220, 220], 13),
        _ => (format!("{amount}"), [220, 220, 220], 13),
    }
}

fn unpack_rgb(argb: u32) -> [u8; 3] {
    [
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    ]
}

fn unpack_rgba(argb: u32) -> [u8; 4] {
    let a = ((argb >> 24) & 0xFF) as u8;
    let alpha = if a == 0 { 255 } else { a };
    [
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
        alpha,
    ]
}

fn brighten_rgb(rgb: [u8; 3], delta: u8) -> [u8; 3] {
    [
        rgb[0].saturating_add(delta),
        rgb[1].saturating_add(delta),
        rgb[2].saturating_add(delta),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_world_overlay_widget_classifies_overlay_hud_and_normal_tags() {
        let overlay_tags = [
            QUEST_MARKER_DRAW_TAG,
            CHAT_BUBBLE_DRAW_TAG,
            HP_BAR_DRAW_TAG,
            NAMEPLATE_DRAW_TAG,
            STALL_BANNER_DRAW_TAG,
            COMBAT_FEEDBACK_DRAW_TAG,
            GROUND_OBJECT_LABEL_DRAW_TAG,
            HOVER_SELECT_RING_DRAW_TAG,
        ];
        for tag in overlay_tags {
            assert!(
                is_world_overlay_widget(tag),
                "expected overlay tag {tag:?} to match"
            );
        }

        for hud_slot in [0, 2, 3, 4, 6, 7, 9, 10] {
            let tag = WidgetId::new(u32::MAX, hud_slot);
            assert!(
                !is_world_overlay_widget(tag),
                "expected 2D HUD tag {tag:?} not to match"
            );
        }

        for normal in [
            WidgetId::new(0, 0),
            WidgetId::new(0, 5),
            WidgetId::new(0x1234_5678, 11),
            WidgetId::new(u32::MAX - 1, 16),
        ] {
            assert!(
                !is_world_overlay_widget(normal),
                "expected normal widget {normal:?} not to match"
            );
        }
    }

    #[test]
    fn format_combat_feedback_renders_dodge_and_dy_kinds() {
        assert_eq!(
            format_combat_feedback(6, 0),
            ("Né".to_string(), [255, 64, 64], 14)
        );
        assert_eq!(
            format_combat_feedback(7, 0),
            ("Né".to_string(), [248, 248, 248], 14)
        );
        assert_eq!(
            format_combat_feedback(8, 0),
            ("Đỡ".to_string(), [255, 64, 64], 14)
        );
        assert_eq!(
            format_combat_feedback(9, 0),
            ("Đỡ".to_string(), [248, 248, 248], 14)
        );

        assert_eq!(
            format_combat_feedback(0, 120),
            ("-120".to_string(), [255, 64, 64], 14)
        );
        assert_eq!(
            format_combat_feedback(1, 50),
            ("+50".to_string(), [80, 240, 96], 14)
        );
        assert_eq!(
            format_combat_feedback(2, 75),
            ("-75".to_string(), [248, 248, 248], 14)
        );
        assert_eq!(
            format_combat_feedback(3, 300),
            ("300!".to_string(), [255, 224, 64], 16)
        );
        assert_eq!(
            format_combat_feedback(4, 25),
            ("+25".to_string(), [96, 184, 255], 14)
        );
        assert_eq!(
            format_combat_feedback(5, 500),
            ("EXP +500".to_string(), [255, 212, 72], 14)
        );
        assert_eq!(
            format_combat_feedback(10, 0),
            ("MISS".to_string(), [220, 220, 220], 13)
        );
        assert_eq!(
            format_combat_feedback(10, 42),
            ("42".to_string(), [220, 220, 220], 13)
        );
    }

    #[test]
    fn feedback_lifetime_ticks_matches_legacy_table_for_markup_kinds() {
        assert_eq!(feedback_lifetime_ticks(6), 8);
        assert_eq!(feedback_lifetime_ticks(7), 8);
        assert_eq!(feedback_lifetime_ticks(8), 7);
        assert_eq!(feedback_lifetime_ticks(9), 7);
        assert_eq!(feedback_lifetime_ticks(99), 54);
    }

    #[test]
    fn emit_combat_feedback_emits_dodge_text_for_zero_amount_kind_6_and_7() {
        let viewport = RectI::new(0, 0, 800, 600);
        let camera = IsometricCamera::with_focus(0, 0, 800, 600);
        let mut draw_list = DrawList::default();

        let red_dodge = CombatFeedbackDescriptor {
            entity_dw_id: 1,
            world_mps: (0, 0),
            horizontal_offset: 15,
            amount: 0,
            kind: 6,
            remaining_ticks: 8,
            aliases: vec!["(redmiss)".into()],
            blood_config: None,
        };
        emit_combat_feedback(&mut draw_list, viewport, &camera, &red_dodge);
        assert_eq!(draw_list.stats.texts, 1);

        let white_dodge = CombatFeedbackDescriptor {
            entity_dw_id: 1,
            world_mps: (0, 0),
            horizontal_offset: -15,
            amount: 0,
            kind: 7,
            remaining_ticks: 8,
            aliases: vec!["(whitemiss)".into()],
            blood_config: None,
        };
        emit_combat_feedback(&mut draw_list, viewport, &camera, &white_dodge);
        assert_eq!(draw_list.stats.texts, 2);

        let texts: Vec<&UiTextCmd> = draw_list
            .items
            .iter()
            .filter_map(|item| match item {
                DrawItem::Text(cmd) => Some(cmd),
                _ => None,
            })
            .collect();
        assert_eq!(texts.len(), 2);

        assert_eq!(texts[0].widget, COMBAT_FEEDBACK_DRAW_TAG);
        assert_eq!(texts[0].text.as_ref(), "Né");
        assert_eq!(texts[0].color, [255, 64, 64]);
        assert_eq!(texts[0].font, 14);

        assert_eq!(texts[1].widget, COMBAT_FEEDBACK_DRAW_TAG);
        assert_eq!(texts[1].text.as_ref(), "Né");
        assert_eq!(texts[1].color, [248, 248, 248]);
        assert_eq!(texts[1].font, 14);
    }

    #[test]
    fn emit_combat_feedback_applies_blood_config_offsets() {
        let viewport = RectI::new(0, 0, 800, 600);
        let camera = IsometricCamera::with_focus(0, 0, 800, 600);
        let mut draw_list = DrawList::default();

        let feedback = CombatFeedbackDescriptor {
            entity_dw_id: 1,
            world_mps: (0, 0),
            horizontal_offset: 0,
            amount: 100,
            kind: 5,
            remaining_ticks: 22,
            aliases: Vec::new(),
            blood_config: Some(jx2_render::BloodPopConfig {
                time: 27,
                speed: 1,
                dir: 1,
                h_offset: -50,
                x_offset: 12,
                ..Default::default()
            }),
        };
        emit_combat_feedback(&mut draw_list, viewport, &camera, &feedback);

        let cmd = draw_list
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::Text(cmd) => Some(cmd),
                _ => None,
            })
            .expect("expected one combat feedback text cmd");
        assert_eq!(cmd.rect.x + cmd.rect.width / 2, 412);
        assert_eq!(cmd.rect.y + cmd.rect.height / 2, 289);
    }

    fn make_hp_bar(
        width: u32,
        height: u32,
        life_percent: u8,
        fill_width: u32,
    ) -> HealthBarDescriptor {
        HealthBarDescriptor {
            screen: jx2_render::ScreenCoord { x: 400.0, y: 300.0 },
            z_offset: 0,
            width,
            height,
            life_percent,
            fill_width,
            colors: jx2_world::HpBarColors {
                fill_argb: 0x0000_FF00,
                empty_argb: 0x00A0_A0A0,
            },
        }
    }

    #[test]
    fn hp_bar_full_hp_emits_single_borderless_50x3_quad() {
        let viewport = RectI::new(0, 0, 800, 600);
        let mut draw_list = DrawList::default();
        emit_health_bar(&mut draw_list, viewport, make_hp_bar(50, 3, 100, 50));

        assert_eq!(draw_list.stats.quads, 1);
        let quads: Vec<&UiQuad> = draw_list.quads().collect();
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].widget, HP_BAR_DRAW_TAG);
        assert_eq!(quads[0].key, SpriteKey::SOLID);
        assert_eq!(quads[0].dst, RectI::new(375, 297, 50, 3));
        assert_eq!(quads[0].tint, [0, 255, 0, 255]);
        assert_eq!(quads[0].scissor, viewport);
        assert!(!quads.iter().any(|q| q.tint == [16, 16, 20, 220]));
    }

    #[test]
    fn hp_bar_partial_hp_emits_two_contiguous_borderless_quads() {
        let viewport = RectI::new(0, 0, 800, 600);
        let mut draw_list = DrawList::default();
        emit_health_bar(&mut draw_list, viewport, make_hp_bar(50, 3, 50, 25));

        assert_eq!(draw_list.stats.quads, 2);
        let quads: Vec<&UiQuad> = draw_list.quads().collect();
        assert_eq!(quads.len(), 2);

        assert_eq!(quads[0].widget, HP_BAR_DRAW_TAG);
        assert_eq!(quads[0].dst, RectI::new(375, 297, 25, 3));
        assert_eq!(quads[0].tint, [0, 255, 0, 255]);

        assert_eq!(quads[1].widget, HP_BAR_DRAW_TAG);
        assert_eq!(quads[1].dst, RectI::new(400, 297, 25, 3));
        assert_eq!(quads[1].tint, [160, 160, 160, 160]);
        assert_eq!(quads[0].dst.x + quads[0].dst.width, quads[1].dst.x);
        assert!(!quads.iter().any(|q| q.tint == [16, 16, 20, 220]));
    }

    #[test]
    fn hp_bar_boss_uses_60x7_borderless_geometry() {
        let viewport = RectI::new(0, 0, 800, 600);
        let mut draw_list = DrawList::default();
        emit_health_bar(&mut draw_list, viewport, make_hp_bar(60, 7, 50, 30));

        assert_eq!(draw_list.stats.quads, 2);
        let quads: Vec<&UiQuad> = draw_list.quads().collect();
        assert_eq!(quads.len(), 2);

        assert_eq!(quads[0].dst, RectI::new(370, 293, 30, 7));
        assert_eq!(quads[0].tint, [0, 255, 0, 255]);
        assert_eq!(quads[1].dst, RectI::new(400, 293, 30, 7));
        assert_eq!(quads[1].tint, [160, 160, 160, 160]);
        assert!(!quads.iter().any(|q| q.tint == [16, 16, 20, 220]));
    }

    #[test]
    fn hp_bar_zero_hp_emits_only_empty_remainder_quad() {
        let viewport = RectI::new(0, 0, 800, 600);
        let mut draw_list = DrawList::default();
        emit_health_bar(&mut draw_list, viewport, make_hp_bar(50, 3, 0, 0));

        assert_eq!(draw_list.stats.quads, 1);
        let quads: Vec<&UiQuad> = draw_list.quads().collect();
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].widget, HP_BAR_DRAW_TAG);
        assert_eq!(quads[0].dst, RectI::new(375, 297, 50, 3));
        assert_eq!(quads[0].tint, [160, 160, 160, 160]);
        assert!(!quads.iter().any(|q| q.tint == [16, 16, 20, 220]));
    }
}
