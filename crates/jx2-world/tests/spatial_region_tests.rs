use jx2_render::coords::{
    map_to_mps, mps_to_map, RegionCoord, WorldMpsCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH,
};
use jx2_world::{FiveElementSeries, NpcKind, NpcTemplate, NpcTemplateTable, WorldState};

fn make_test_table() -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.insert(NpcTemplate {
        template_id: 1,
        name: "Test Warrior".to_string(),
        kind: NpcKind::Player,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 500,
        walk_speed: 5,
        npc_res_type: "std_man".to_string(),
        replace_res: String::new(),
    });
    table.insert(NpcTemplate {
        template_id: 2,
        name: "Test Monster".to_string(),
        kind: NpcKind::Monster,
        series_def: FiveElementSeries::Fire,
        series_atk: FiveElementSeries::Fire,
        life_max: 300,
        walk_speed: 8,
        npc_res_type: "std_wolf".to_string(),
        replace_res: String::new(),
    });
    table
}

#[test]
fn spatial_mapping_uses_canonical_coords_crate() {
    let table = make_test_table();
    let mut world = WorldState::new(table);

    // Recenter active window around region (10, 20)
    world.recenter_region_window(RegionCoord::new(10, 20));

    // Calculate an MPS coordinate within region (10, 20), cell (5, 12), offset (10, 20)
    let mps_x = 10 * 512 + 5 * 32 + 10; // 5290
    let mps_y = 20 * 1024 + 12 * 32 + 20; // 20884
    let world_mps = WorldMpsCoord::new_2d(mps_x, mps_y);

    let key = world
        .spawn_from_setting_idx(101, 0x0001_0001, Some((mps_x, mps_y)))
        .expect("Spawn entity");

    let ent = world.get(key).expect("Entity must exist");
    assert_eq!(ent.spatial.region, RegionCoord::new(10, 20));
    assert_eq!(ent.spatial.cell_x, 5);
    assert_eq!(ent.spatial.cell_y, 12);
    assert_eq!(ent.spatial.dx_fixed, 10 << 10);
    assert_eq!(ent.spatial.dy_fixed, 20 << 10);
    assert_eq!(ent.mps_pos(), world_mps);

    // Verify cell occupancy in active region
    let reg = world
        .get_region(RegionCoord::new(10, 20))
        .expect("Region must be active");
    assert_eq!(reg.npc_ref(5, 12), 1);
    assert!(reg.has_npc_at(5, 12));
    assert!(!reg.has_npc_at(5, 13));

    // Move within the cell by sub-cell offset
    let new_mps = WorldMpsCoord::new_2d(mps_x + 5, mps_y + 8);
    world
        .set_entity_mps_pos(key, new_mps)
        .expect("Move entity MPS");

    let updated = world.get(key).expect("Entity must exist");
    assert_eq!(updated.spatial.region, RegionCoord::new(10, 20));
    assert_eq!(updated.spatial.cell_x, 5);
    assert_eq!(updated.spatial.cell_y, 12);
    assert_eq!(updated.spatial.dx_fixed, 15 << 10);
    assert_eq!(updated.spatial.dy_fixed, 28 << 10);
    assert_eq!(updated.mps_pos(), new_mps);

    // Ensure cell occupancy count did not double during intra-cell move
    let reg_after = world.get_region(RegionCoord::new(10, 20)).unwrap();
    assert_eq!(reg_after.npc_ref(5, 12), 1);
}

#[test]
fn cross_region_handover_moves_entity_and_cell_refs_atomically() {
    let table = make_test_table();
    let mut world = WorldState::new(table);

    // Window centered on region (10, 10): covers rx 9..11, ry 9..11
    world.recenter_region_window(RegionCoord::new(10, 10));

    // Place entity at the east edge of region (10, 10): cell_x = 15, cell_y = 10
    // MPS: rx * 512 + 15 * 32 + 16 = 5120 + 480 + 16 = 5616
    //      ry * 1024 + 10 * 32 + 16 = 10240 + 320 + 16 = 10576
    let initial_mps = WorldMpsCoord::new_2d(5616, 10576);
    let key = world
        .spawn_from_setting_idx(201, 0x0002_0001, Some((initial_mps.x, initial_mps.y)))
        .expect("Spawn entity at region east boundary");

    {
        let reg_10 = world.get_region(RegionCoord::new(10, 10)).unwrap();
        assert_eq!(reg_10.npc_ref(15, 10), 1);
        assert!(reg_10.entities.contains(&key));

        let reg_11 = world.get_region(RegionCoord::new(11, 10)).unwrap();
        assert_eq!(reg_11.npc_ref(0, 10), 0);
        assert!(!reg_11.entities.contains(&key));
    }

    // Step 32 MPS East crossing the region boundary into region (11, 10), cell (0, 10)
    // New MPS: 5616 + 32 = 5648 (5648 >> 9 = 11, local_x = 5648 - 5632 = 16, cell_x = 0)
    let east_mps = WorldMpsCoord::new_2d(5648, 10576);
    world
        .set_entity_mps_pos(key, east_mps)
        .expect("Cross boundary move");

    let ent = world.get(key).expect("Entity must exist");
    assert_eq!(ent.spatial.region, RegionCoord::new(11, 10));
    assert_eq!(ent.spatial.cell_x, 0);
    assert_eq!(ent.spatial.cell_y, 10);
    assert_eq!(ent.mps_pos(), east_mps);

    // AC-3: Atomically decremented old region (10, 10), removed from old entities list,
    // incremented east region (11, 10), and inserted into east entities list
    let reg_10_after = world.get_region(RegionCoord::new(10, 10)).unwrap();
    assert_eq!(
        reg_10_after.npc_ref(15, 10),
        0,
        "Old cell occupancy must be 0"
    );
    assert!(
        !reg_10_after.entities.contains(&key),
        "Old region must not contain entity"
    );

    let reg_11_after = world.get_region(RegionCoord::new(11, 10)).unwrap();
    assert_eq!(
        reg_11_after.npc_ref(0, 10),
        1,
        "New cell occupancy must be 1"
    );
    assert!(
        reg_11_after.entities.contains(&key),
        "New region must contain entity"
    );
}

#[test]
fn entity_cell_move_and_despawn_updates_region_npc_ref_counts() {
    let table = make_test_table();
    let mut world = WorldState::new(table);

    world.recenter_region_window(RegionCoord::new(5, 5));

    // Spawn entity at cell (4, 8) in region (5, 5)
    // MPS: 5 * 512 + 4 * 32 = 2560 + 128 = 2688
    //      5 * 1024 + 8 * 32 = 5120 + 256 = 5376
    let key = world
        .spawn_from_setting_idx(301, 0x0002_0001, Some((2688, 5376)))
        .expect("Spawn entity");

    {
        let reg = world.get_region(RegionCoord::new(5, 5)).unwrap();
        assert_eq!(reg.npc_ref(4, 8), 1);
        assert_eq!(reg.npc_ref(5, 8), 0);
    }

    // Move cell: (4, 8) -> (5, 8) within region (5, 5)
    world
        .set_entity_mps_pos(key, WorldMpsCoord::new_2d(2688 + 32, 5376))
        .expect("Move cell");

    {
        let reg = world.get_region(RegionCoord::new(5, 5)).unwrap();
        assert_eq!(
            reg.npc_ref(4, 8),
            0,
            "Previous cell ref must decrement to 0"
        );
        assert_eq!(reg.npc_ref(5, 8), 1, "New cell ref must increment to 1");
    }

    // AC-4: Despawn entity via remove_entity decrements cell occupancy to 0 and unlinks from region
    let removed = world.remove_entity(key).expect("Remove entity");
    assert_eq!(removed.dw_id, 301);

    {
        let reg = world.get_region(RegionCoord::new(5, 5)).unwrap();
        assert_eq!(
            reg.npc_ref(5, 8),
            0,
            "Despawned cell occupancy must return to 0"
        );
        assert!(
            !reg.entities.contains(&key),
            "Despawned entity must be unlinked from region"
        );
    }

    assert!(world.get(key).is_none());
}

#[test]
fn recentering_3x3_region_window_preserves_overlapping_regions_and_prunes_out_of_bounds() {
    let table = make_test_table();
    let mut world = WorldState::new(table);

    // Initial 3x3 window centered at (10, 10):
    // Covers rx: [9, 10, 11], ry: [9, 10, 11]
    world.recenter_region_window(RegionCoord::new(10, 10));

    // 1. Local Player in Center region (10, 10)
    let p_mps = WorldMpsCoord::new_2d(10 * 512 + 100, 10 * 1024 + 100);
    let player_key = world
        .spawn_from_setting_idx(1, 0x0001_0050, Some((p_mps.x, p_mps.y)))
        .expect("Spawn local player");
    world.set_local_player(player_key);

    // 2. Remote Entity 1 in East region (11, 10) — will be kept in new window!
    let r1_mps = WorldMpsCoord::new_2d(11 * 512 + 100, 10 * 1024 + 100);
    let r1_key = world
        .spawn_from_setting_idx(2, 0x0002_0001, Some((r1_mps.x, r1_mps.y)))
        .expect("Spawn remote entity 1 (East)");

    // 3. Remote Entity 2 in West region (9, 10) — will be pruned after East shift!
    let r2_mps = WorldMpsCoord::new_2d(9 * 512 + 100, 10 * 1024 + 100);
    let r2_key = world
        .spawn_from_setting_idx(3, 0x0002_0001, Some((r2_mps.x, r2_mps.y)))
        .expect("Spawn remote entity 2 (West)");

    assert_eq!(world.entity_count(), 3);
    assert!(world.subworld.is_region_active(RegionCoord::new(9, 10)));
    assert!(world.subworld.is_region_active(RegionCoord::new(11, 10)));

    // Shift window East: new center is (11, 10)
    // New window covers rx: [10, 11, 12], ry: [9, 10, 11]
    // Overlapping 6 regions preserved: (10, y) and (11, y) for y in [9, 10, 11]
    // Out-of-bounds 3 regions pruned: (9, y) for y in [9, 10, 11]
    world.recenter_region_window(RegionCoord::new(11, 10));

    assert_eq!(world.subworld.center_region, Some(RegionCoord::new(11, 10)));
    assert!(!world.subworld.is_region_active(RegionCoord::new(9, 10)));
    assert!(world.subworld.is_region_active(RegionCoord::new(10, 10)));
    assert!(world.subworld.is_region_active(RegionCoord::new(11, 10)));
    assert!(world.subworld.is_region_active(RegionCoord::new(12, 10)));

    // AC-5: Remote entity 2 in pruned region (9, 10) is cleanly despawned
    assert!(
        world.get(r2_key).is_none(),
        "Remote entity in out-of-bounds region must be pruned"
    );
    assert_eq!(world.get_by_dw_id(3), None);

    // AC-5: Remote entity 1 in preserved region (11, 10) remains intact
    assert!(
        world.get(r1_key).is_some(),
        "Remote entity in overlapping region must be preserved"
    );
    let reg_11 = world.get_region(RegionCoord::new(11, 10)).unwrap();
    assert!(reg_11.entities.contains(&r1_key));

    // AC-5: Local player in (10, 10) remains intact even across window operations
    assert!(
        world.get(player_key).is_some(),
        "Local player must always be preserved"
    );
    let reg_10 = world.get_region(RegionCoord::new(10, 10)).unwrap();
    assert!(reg_10.entities.contains(&player_key));

    assert_eq!(world.entity_count(), 2);
}

#[test]
fn negative_and_boundary_coordinates_handled_correctly() {
    let table = make_test_table();
    let mut world = WorldState::new(table);

    // Center at (0, 0)
    world.recenter_region_window(RegionCoord::new(0, 0));

    // Negative coordinate (-100, -200)
    let neg_mps = WorldMpsCoord::new_2d(-100, -200);
    let map_coord = mps_to_map(neg_mps);

    assert_eq!(map_coord.region, RegionCoord::new(-1, -1));
    assert!(map_coord.cell_x >= 0 && map_coord.cell_x < REGION_CELL_WIDTH);
    assert!(map_coord.cell_y >= 0 && map_coord.cell_y < REGION_CELL_HEIGHT);

    // Roundtrip back to MPS
    let roundtrip_mps = map_to_mps(&map_coord);
    assert_eq!(roundtrip_mps, neg_mps);

    // Spawn at negative position
    let key = world
        .spawn_from_setting_idx(401, 0x0002_0001, Some((neg_mps.x, neg_mps.y)))
        .expect("Spawn at negative coordinate");

    let ent = world.get(key).unwrap();
    assert_eq!(ent.spatial.region, RegionCoord::new(-1, -1));
    assert_eq!(ent.mps_pos(), neg_mps);

    let reg_neg = world.get_region(RegionCoord::new(-1, -1)).unwrap();
    assert!(reg_neg.entities.contains(&key));
    assert_eq!(reg_neg.npc_ref(ent.spatial.cell_x, ent.spatial.cell_y), 1);
}

#[test]
fn sync_world_unpacks_region_id_and_sets_subworld() {
    let table = make_test_table();
    let mut world = WorldState::new(table);

    let target_coord = RegionCoord::new(15, 25);
    let packed_region_id = target_coord.region_id();

    // S2C 0x22 sync_world
    world.sync_world(77, packed_region_id, 3);

    assert_eq!(world.subworld.subworld_id, 77);
    assert_eq!(world.subworld.weather, 3);
    assert_eq!(world.subworld.center_region, Some(target_coord));
    assert!(world.subworld.is_region_active(target_coord));
}
