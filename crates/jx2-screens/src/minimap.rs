use jx2_app::GameSession;
use jx2_ui::{DrawItem, DrawList, PointI, RectI, SpriteKey, UiQuad, UiTextCmd, WidgetId};
use jx2_world::{EntityKey, EntityVisibility, NpcKind, VisibilityOutcome};

const PIXELS_PER_MPS: f32 = 1.0;
const MINIMAP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 0);
const MAP_BUTTON_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 3);

pub(crate) fn draw_minimap(session: &GameSession, viewport: (i32, i32)) -> DrawList {
    let mut list = DrawList::default();
    let world = &session.sim.world;
    let Some((local_key, (local_x, local_y))) = minimap_player_position(session) else {
        return list;
    };
    let (width, height) = viewport;
    let panel = minimap_bounds(viewport).intersect(&RectI::new(0, 0, width, height));
    if panel.is_empty() {
        return list;
    }

    push_quad(&mut list, MINIMAP_DRAW_TAG, panel, panel, [21, 34, 48, 224]);
    let center = panel.center();
    for (key, entity) in world.active_entities() {
        if key == local_key
            || !matches!(
                world.evaluate_visibility(key),
                VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
            )
        {
            continue;
        }
        let Some((x, y)) = session.visual_entity_mps(entity.dw_id) else {
            continue;
        };
        let point = PointI::from((
            center.x as f32 + (x - local_x) * PIXELS_PER_MPS,
            center.y as f32 + (y - local_y) * PIXELS_PER_MPS,
        ));
        if !panel.contains(point) {
            continue;
        }
        let tint = match entity.kind {
            NpcKind::Player => [116, 170, 235, 255],
            NpcKind::Monster | NpcKind::MonsterLow => [247, 162, 107, 255],
            NpcKind::Dialoger => [215, 183, 244, 255],
            _ => [160, 174, 187, 255],
        };
        push_quad(
            &mut list,
            MINIMAP_DRAW_TAG,
            RectI::new(point.x - 1, point.y - 1, 3, 3),
            panel,
            tint,
        );
    }
    push_quad(
        &mut list,
        MINIMAP_DRAW_TAG,
        RectI::new(center.x - 2, center.y - 2, 5, 5),
        panel,
        [124, 233, 205, 255],
    );
    list
}

fn minimap_player_position(session: &GameSession) -> Option<(EntityKey, (f32, f32))> {
    let world = &session.sim.world;
    let key = world.local_player?;
    let player = world.get(key)?;
    Some((key, session.visual_entity_mps(player.dw_id)?))
}

fn minimap_bounds(viewport: (i32, i32)) -> RectI {
    RectI::new(viewport.0.saturating_sub(116).max(0), 16, 100, 100)
}

pub(crate) fn map_button_rect(session: &GameSession, viewport: (i32, i32)) -> Option<RectI> {
    minimap_player_position(session)?;
    let minimap = minimap_bounds(viewport);
    let rect = RectI::new(minimap.x, minimap.bottom() + 4, minimap.width, 24)
        .intersect(&RectI::new(0, 0, viewport.0, viewport.1));
    (!rect.is_empty()).then_some(rect)
}

pub(crate) fn append_map_button(
    list: &mut DrawList,
    session: &GameSession,
    viewport: (i32, i32),
    map_open: bool,
) {
    let Some(rect) = map_button_rect(session, viewport) else {
        return;
    };
    let tint = if map_open {
        [47, 91, 83, 255]
    } else {
        [34, 52, 68, 240]
    };
    push_quad(list, MAP_BUTTON_DRAW_TAG, rect, rect, tint);
    list.items.push(DrawItem::Text(UiTextCmd {
        widget: MAP_BUTTON_DRAW_TAG,
        text: "Map".into(),
        font: 12,
        color: [255, 255, 255],
        border: None,
        rect,
        h_align: 1,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor: rect,
    }));
    list.stats.texts += 1;
}

fn push_quad(list: &mut DrawList, widget: WidgetId, dst: RectI, panel: RectI, tint: [u8; 4]) {
    let dst = dst.intersect(&panel);
    list.items.push(DrawItem::Quad(UiQuad {
        widget,
        key: SpriteKey::SOLID,
        dst,
        tint,
        scissor: panel,
        stretch: true,
        src: None,
    }));
    list.stats.quads += 1;
}
