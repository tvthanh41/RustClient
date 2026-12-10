use jx2_app::GameSession;
use jx2_render::{IsometricCamera, WorldMpsCoord};
use jx2_ui::PointI;
use jx2_world::{
    EntityKey, EntityVisibility, NpcDoing, NpcKind, RelationContext, RelationOutcome, RelationRaw,
    VisibilityOutcome, WorldState,
};

const ENTITY_HALF_WIDTH: f32 = 22.0;
const ENTITY_TOP_OFFSET: f32 = -80.0;
const ENTITY_BOTTOM_OFFSET: f32 = 8.0;
const GROUND_OBJ_HALF_EXTENT: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldHoverTarget {
    Entity(u32),
    GroundObject(u32),
}

/// Picks the front-most active non-local visible entity under `pointer`.
#[must_use]
pub fn pick_world_entity(
    session: &GameSession,
    camera: &IsometricCamera,
    pointer: PointI,
) -> Option<u32> {
    pick_world_entity_filtered(session, camera, pointer, |_, _| true)
}

/// Picks the front-most right-click target entity under `pointer`, falling back to
/// `None` (ground cast) when an `EntityOrGround` (`target_type == 2`, non-self) skill
/// would otherwise hit only friendly or neutral entities.
#[must_use]
pub fn pick_world_entity_for_right_skill(
    session: &GameSession,
    camera: &IsometricCamera,
    pointer: PointI,
) -> Option<u32> {
    let hostile_only = session
        .selected_right_skill()
        .and_then(|(skill_id, _)| session.sim.world.skills.combat_row(skill_id))
        .is_some_and(|row| row.target_type == 2 && (row.valid_object & 0x2) == 0);
    if hostile_only {
        pick_world_entity_filtered(session, camera, pointer, is_hostile_target)
    } else {
        pick_world_entity(session, camera, pointer)
    }
}

fn is_hostile_target(world: &WorldState, target_key: EntityKey) -> bool {
    let relation_ctx = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: None,
    };
    matches!(
        world.evaluate_relation(world.local_player, Some(target_key), &relation_ctx),
        RelationOutcome::Raw(RelationRaw(0x8))
    )
}

fn pick_world_entity_filtered(
    session: &GameSession,
    camera: &IsometricCamera,
    pointer: PointI,
    mut predicate: impl FnMut(&WorldState, EntityKey) -> bool,
) -> Option<u32> {
    let world = &session.sim.world;
    let local_key = world.local_player;
    let mut best: Option<(u32, f32, bool)> = None;

    for (key, entity) in world.active_entities() {
        if Some(key) == local_key
            || matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
            || !predicate(world, key)
        {
            continue;
        }
        if !matches!(
            world.evaluate_visibility(key),
            VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
        ) {
            continue;
        }
        let pos = entity.mps_pos();
        let (vx, vy) = session
            .visual_entity_mps(entity.dw_id)
            .unwrap_or((pos.x as f32, pos.y as f32));
        let world_x = if vx.is_finite() {
            vx.round() as i32
        } else {
            pos.x
        };
        let world_y = if vy.is_finite() {
            vy.round() as i32
        } else {
            pos.y
        };
        let s = camera.world_to_screen(WorldMpsCoord::new(world_x, world_y, entity.map_z));
        let dx = (pointer.x as f32 - s.x).abs();
        let dy = pointer.y as f32 - s.y;
        if !(dx <= ENTITY_HALF_WIDTH && (ENTITY_TOP_OFFSET..=ENTITY_BOTTOM_OFFSET).contains(&dy)) {
            continue;
        }
        let non_player = !matches!(entity.kind, NpcKind::Player);
        if best.is_none_or(|(best_id, best_sy, best_non_player)| {
            s.y > best_sy
                || (s.y == best_sy
                    && (non_player, std::cmp::Reverse(entity.dw_id))
                        > (best_non_player, std::cmp::Reverse(best_id)))
        }) {
            best = Some((entity.dw_id, s.y, non_player));
        }
    }

    best.map(|(dw_id, _, _)| dw_id)
}

/// Picks the closest ground object (`KObj`) within a 36x36px box around its projected origin.
#[must_use]
pub fn pick_ground_object(
    session: &GameSession,
    camera: &IsometricCamera,
    pointer: PointI,
) -> Option<u32> {
    let mut best: Option<(u32, f32)> = None;

    for obj in session.sim.world.ground_objects.iter() {
        if !obj.is_selectable() {
            continue;
        }
        let s = camera.world_to_screen(WorldMpsCoord::new(obj.mps_x, obj.mps_y, 0));
        let dx = pointer.x as f32 - s.x;
        let dy = pointer.y as f32 - s.y;
        if !(dx.abs() <= GROUND_OBJ_HALF_EXTENT && dy.abs() <= GROUND_OBJ_HALF_EXTENT) {
            continue;
        }
        let dist_sq = dx * dx + dy * dy;
        let is_better = match best {
            None => true,
            Some((best_id, best_dist)) => {
                dist_sq < best_dist || (dist_sq == best_dist && obj.obj_id < best_id)
            }
        };
        if is_better {
            best = Some((obj.obj_id, dist_sq));
        }
    }

    best.map(|(obj_id, _)| obj_id)
}
