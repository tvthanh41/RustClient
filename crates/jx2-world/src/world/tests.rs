use super::*;
use crate::nameplate::{build_overhead, OverheadDisplayOptions};
use crate::overhead_color::NameColorPalette;
use jx2_render::coords::IsometricCamera;

fn test_entity(dw_id: u32, kind: NpcKind) -> WorldEntity {
    WorldEntity {
        template_id: 1,
        level: 10,
        kind,
        camp: 1,
        current_camp: 1,
        name: format!("Entity{dw_id}"),
        walk_speed: 8,
        run_speed: 12,
        jump_speed: 20,
        spatial: mps_to_map(WorldMpsCoord::new_2d(3 * 512, 3 * 1024)),
        ..WorldEntity::new_baseline(dw_id)
    }
}

#[test]
fn world_selection_tracks_aoi_lifecycle_and_nameplate_fallback() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(100, 0x0003_0003, 0);

    let local_key = world
        .spawn_entity(test_entity(1001, NpcKind::Player))
        .unwrap();
    assert!(world.bind_local_player_counterpart(local_key, 1001));
    let mob_key = world
        .spawn_entity(test_entity(2002, NpcKind::CombatNpc))
        .unwrap();
    let other_key = world
        .spawn_entity(test_entity(3003, NpcKind::Player))
        .unwrap();

    assert_eq!(world.selected_entity(), None);
    assert!(!world.select_entity_by_dw_id(9999));
    assert_eq!(world.selected_entity(), None);

    assert!(world.select_entity_by_dw_id(2002));
    assert_eq!(world.selected_entity(), Some(mob_key));

    // Missing dw_id must preserve the current selection.
    assert!(!world.select_entity_by_dw_id(9999));
    assert_eq!(world.selected_entity(), Some(mob_key));

    // build_overhead uses world.selected_entity() when options.selected_target is None.
    let cam = IsometricCamera::new(800, 600);
    let palette = NameColorPalette::default();
    let opts = OverheadDisplayOptions {
        show_all_life: false,
        show_all_name: false,
        selected_target: None,
        ..OverheadDisplayOptions::default()
    };
    let selected_ov = build_overhead(&world, mob_key, &cam, &palette, &opts)
        .expect("selected combat npc should draw HP bar via world.selected_entity()");
    assert!(selected_ov.health_bar.is_some());

    // Removing a different entity preserves selection; removing selected clears it.
    assert!(world.remove_entity(other_key).is_some());
    assert_eq!(world.selected_entity(), Some(mob_key));
    assert!(world.remove_entity(mob_key).is_some());
    assert_eq!(world.selected_entity(), None);

    // sync_world clears selection.
    let again_key = world
        .spawn_entity(test_entity(2002, NpcKind::CombatNpc))
        .unwrap();
    assert!(world.select_entity_by_dw_id(2002));
    assert_eq!(world.selected_entity(), Some(again_key));
    world.sync_world(101, 0x0003_0003, 0);
    assert_eq!(world.selected_entity(), None);
}

#[test]
fn collect_active_entity_keys_into_excludes_stale_region_keys_from_seen() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(100, 0x0003_0003, 0);

    let live_key = world
        .spawn_entity(test_entity(1001, NpcKind::Player))
        .unwrap();
    let stale_key = world
        .spawn_entity(test_entity(1002, NpcKind::CombatNpc))
        .unwrap();
    assert!(world.remove_entity(stale_key).is_some());

    // Inject a stale key and a duplicate live key into an active region.
    let center_coord = world.subworld.active_regions().next().unwrap().id();
    let region = world
        .subworld
        .get_region_mut(center_coord)
        .expect("active region");
    region.entities.push(stale_key);
    region.entities.push(live_key);

    let mut seen = HashSet::from([stale_key]);
    let mut out = vec![stale_key];
    world.collect_active_entity_keys_into(&mut seen, &mut out);

    assert_eq!(out, vec![live_key]);
    assert!(seen.contains(&live_key));
    assert!(
        !seen.contains(&stale_key),
        "stale/missing region key must not be inserted into seen"
    );
    assert_eq!(seen.len(), out.len());
}
