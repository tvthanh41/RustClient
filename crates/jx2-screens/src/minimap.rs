use jx2_app::GameSession;
use jx2_ui::{DrawItem, DrawList, PointI, RectI, SpriteKey, UiQuad, WidgetId};
use jx2_world::{EntityVisibility, NpcKind, VisibilityOutcome};

const PIXELS_PER_MPS: f32 = 1.0;
const MINIMAP_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 0);

pub(crate) fn draw_minimap(session: &GameSession, viewport: (i32, i32)) -> DrawList {
    let mut list = DrawList::default();
    let world = &session.sim.world;
    let Some((local_key, local)) = world
        .local_player
        .and_then(|key| world.get(key).map(|entity| (key, entity)))
    else {
        return list;
    };
    let Some((local_x, local_y)) = session.visual_entity_mps(local.dw_id) else {
        return list;
    };
    let (width, height) = viewport;
    let panel = RectI::new(width.saturating_sub(116).max(0), 16, 100, 100)
        .intersect(&RectI::new(0, 0, width, height));
    if panel.is_empty() {
        return list;
    }

    push_quad(&mut list, panel, panel, [21, 34, 48, 224]);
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
            RectI::new(point.x - 1, point.y - 1, 3, 3),
            panel,
            tint,
        );
    }
    push_quad(
        &mut list,
        RectI::new(center.x - 2, center.y - 2, 5, 5),
        panel,
        [124, 233, 205, 255],
    );
    list
}

fn push_quad(list: &mut DrawList, dst: RectI, panel: RectI, tint: [u8; 4]) {
    let dst = dst.intersect(&panel);
    list.items.push(DrawItem::Quad(UiQuad {
        widget: MINIMAP_DRAW_TAG,
        key: SpriteKey::SOLID,
        dst,
        tint,
        scissor: panel,
        stretch: true,
        src: None,
    }));
    list.stats.quads += 1;
}
