use jx2_render::coords::{
    map_to_mps, mps_to_map, MapCellCoord, RegionCoord, WorldMpsCoord, REGION_CELL_HEIGHT,
    REGION_CELL_WIDTH,
};
use jx2_world::{
    EntityKey, FiveElementSeries, KRegion, KSubWorld, NpcKind, NpcTemplate, NpcTemplateTable,
    WorldError, WorldState, COLLISION_CLEAR, COLLISION_MONSTER, COLLISION_NPC, DIR_EAST, DIR_NORTH,
    DIR_SOUTH, DIR_WEST,
};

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
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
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
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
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

    // Place player at the east edge of region (10, 10): cell_x = 15, cell_y = 10
    // MPS: rx * 512 + 15 * 32 + 16 = 5120 + 480 + 16 = 5616
    //      ry * 1024 + 10 * 32 + 16 = 10240 + 320 + 16 = 10576
    let initial_mps = WorldMpsCoord::new_2d(5616, 10576);
    let key = world
        .spawn_from_setting_idx(201, 0x0001_0001, Some((initial_mps.x, initial_mps.y)))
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
    let key = world
        .spawn_from_setting_idx(
            301,
            0x0001_0001,
            Some((5 * 512 + 4 * 32, 5 * 1024 + 8 * 32)),
        )
        .expect("Spawn entity");

    {
        let reg = world.get_region(RegionCoord::new(5, 5)).unwrap();
        assert_eq!(reg.npc_ref(4, 8), 1);
        assert_eq!(reg.npc_ref(5, 8), 0);
    }

    // Move cell: (4, 8) -> (5, 8) within region (5, 5)
    world
        .set_entity_mps_pos(
            key,
            WorldMpsCoord::new_2d(5 * 512 + 5 * 32, 5 * 1024 + 8 * 32),
        )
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
fn recentering_3x3_window_preserves_remote_entities_and_buffers_in_pool() {
    // Finding A1 & A4 Verification
    let table = make_test_table();
    let mut world = WorldState::new(table);

    // Initial window centered at (10, 10)
    world.recenter_region_window(RegionCoord::new(10, 10));

    // 1. Local Player in Center region (10, 10)
    let p_mps = WorldMpsCoord::new_2d(10 * 512 + 100, 10 * 1024 + 100);
    let player_key = world
        .spawn_from_setting_idx(1, 0x0001_0050, Some((p_mps.x, p_mps.y)))
        .expect("Spawn local player");
    assert!(world.set_local_player(player_key));

    // 2. Remote Entity 1 in East region (11, 10)
    let r1_mps = WorldMpsCoord::new_2d(11 * 512 + 100, 10 * 1024 + 100);
    let r1_key = world
        .spawn_from_setting_idx(2, 0x0001_0001, Some((r1_mps.x, r1_mps.y)))
        .expect("Spawn remote entity 1 (East)");

    // 3. Remote Entity 2 in West region (9, 10)
    let r2_mps = WorldMpsCoord::new_2d(9 * 512 + 100, 10 * 1024 + 100);
    let r2_key = world
        .spawn_from_setting_idx(3, 0x0001_0001, Some((r2_mps.x, r2_mps.y)))
        .expect("Spawn remote entity 2 (West)");

    assert_eq!(world.entity_count(), 3);
    assert!(world.subworld.is_region_active(RegionCoord::new(9, 10)));
    assert!(world.subworld.is_region_active(RegionCoord::new(11, 10)));

    // Shift window East: new center is (11, 10)
    // New active 3x3 window: rx in [10, 11, 12], ry in [9, 10, 11]
    world.recenter_region_window(RegionCoord::new(11, 10));

    // Region (9, 10) is no longer in the active 3x3 window, BUT is preserved in 15-slot pool!
    assert!(!world.subworld.is_region_active(RegionCoord::new(9, 10)));
    assert!(world.subworld.is_region_loaded(RegionCoord::new(9, 10)));

    // A1 INVARIANT: Remote entity 2 is NEVER despawned on a window shift!
    assert!(
        world.get(r2_key).is_some(),
        "Remote entity 2 must remain in WorldState even when region leaves active 3x3 window"
    );
    assert_eq!(world.get_by_dw_id(3), Some(r2_key));
    assert!(world.get(r1_key).is_some());
    assert_eq!(world.entity_count(), 3);

    // Shift far away: center is now (20, 20) -> region (9, 10) is evicted from the 15-slot pool
    world.recenter_region_window(RegionCoord::new(20, 20));
    assert!(!world.subworld.is_region_loaded(RegionCoord::new(9, 10)));

    // A1 INVARIANT: Even when region is evicted from pool, the entity remains alive in WorldState
    // with region_slot set to None (replicates FUN_005AFF10)
    let ent2 = world
        .get(r2_key)
        .expect("Entity 2 must still survive eviction");
    assert_eq!(ent2.region_slot, None);
    assert_eq!(world.get_by_dw_id(3), Some(r2_key));
    assert!(world.get(r1_key).is_some());
    assert_eq!(world.entity_count(), 3);

    // Shift back West: the region is re-created and the detached entity is
    // re-linked at its original cell by the relink pass.
    world.recenter_region_window(RegionCoord::new(9, 10));
    let reg_back = world.get_region(RegionCoord::new(9, 10)).unwrap();
    assert!(
        reg_back.entities.contains(&r2_key),
        "Detached entity must be re-linked when its region reloads"
    );
    let r2_spatial = world.get(r2_key).unwrap().spatial;
    assert_eq!(reg_back.npc_ref(r2_spatial.cell_x, r2_spatial.cell_y), 1);
    assert_eq!(
        world.get(r2_key).unwrap().region_slot,
        Some(reg_back.slot_index()),
        "region_slot must track the owning pool slot"
    );
}

#[test]
fn sync_world_clears_old_entities_and_resets_subworld() {
    // Finding A2 Verification (0x00494430 / 0x0055444c: preserve & detach local player, remove non-local)
    let table = make_test_table();
    let mut world = WorldState::new(table);

    world.recenter_region_window(RegionCoord::new(5, 5));

    // Spawn entities on map 1
    let key1 = world
        .spawn_from_setting_idx(1001, 0x0001_0001, Some((5 * 512 + 10, 5 * 1024 + 10)))
        .unwrap();
    let key2 = world
        .spawn_from_setting_idx(1002, 0x0001_0001, Some((5 * 512 + 20, 5 * 1024 + 20)))
        .unwrap();
    assert!(world.set_local_player(key1));

    assert_eq!(world.entity_count(), 2);
    assert_eq!(world.local_player, Some(key1));

    // S2C 0x22 sync_world arrives for map 99, region (20, 30)
    let target_coord = RegionCoord::new(20, 30);
    world.sync_world(99, target_coord.region_id(), 1);

    // Non-local entities are removed while local_player stays alive and detached (`region_slot == None`).
    assert_eq!(
        world.entity_count(),
        1,
        "Only preserved local player must remain after sync_world"
    );
    assert!(world.get(key1).is_some());
    assert_eq!(world.get(key1).unwrap().region_slot, None);
    assert!(world.get(key2).is_none());
    assert_eq!(world.get_by_dw_id(1001), Some(key1));
    assert_eq!(world.get_by_dw_id(1002), None);
    assert_eq!(world.local_player, Some(key1));
    assert_eq!(world.subworld.subworld_id, 99);
    assert_eq!(world.subworld.center_region, Some(target_coord));

    // Spawning removed non-local dw_id 1002 on new map MUST succeed without DuplicateEntityId!
    let new_spawn =
        world.spawn_from_setting_idx(1002, 0x0001_0001, Some((20 * 512 + 10, 30 * 1024 + 10)));
    assert!(
        new_spawn.is_ok(),
        "Must not collide with old non-local dw_id 1002"
    );

    // Full teardown (unbind + remove_entity) clears local_player and allows respawning dw_id 1001.
    world.unbind_local_player_counterpart(true);
    assert!(world.remove_entity(key1).is_some());
    assert_eq!(world.local_player, None);
    assert_eq!(world.get_by_dw_id(1001), None);
    let respawn_local =
        world.spawn_from_setting_idx(1001, 0x0001_0001, Some((20 * 512 + 10, 30 * 1024 + 10)));
    assert!(
        respawn_local.is_ok(),
        "Must respawn dw_id 1001 after full local teardown"
    );
}

#[test]
fn cell_collision_distinguishes_normal_npc_and_monster_dilation() {
    // Finding A3 Verification (FUN_005AEA50 and FUN_004AC0D0)
    let mut reg = KRegion::new(RegionCoord::new(5, 5), 0);

    // Initial state: cell (5, 5) is completely clear (0)
    assert_eq!(reg.cell_collision(5, 5), COLLISION_CLEAR);
    assert!(reg.can_walk_npc(5, 5));

    // 1. Add normal Player / NPC at cell (5, 5)
    let npc_key = slotmap::KeyData::from_ffi(1).into();
    reg.add_entity(npc_key, NpcKind::Player, 5, 5);

    // Normal NPC: sets +0x0E0 = 1, +0x4E0 = 0
    assert_eq!(reg.npc_ref(5, 5), 1);
    assert_eq!(reg.monster_ref(5, 5), 0);
    assert_eq!(reg.cell_collision(5, 5), COLLISION_NPC); // Returns 4
    assert!(
        reg.can_walk_npc(5, 5),
        "Normal NPCs can be walked through per original MoveOneStep"
    );

    // 2. Add Monster at cell (10, 10)
    let monster_key = slotmap::KeyData::from_ffi(2).into();
    reg.add_entity(monster_key, NpcKind::Monster, 10, 10);

    // Monster: sets +0x0E0 at (10, 10), and dilates 3x3 into +0x4E0 (9..=11, 9..=11)
    assert_eq!(reg.npc_ref(10, 10), 1);
    assert_eq!(reg.monster_ref(10, 10), 1);
    assert_eq!(
        reg.cell_collision(10, 10),
        COLLISION_MONSTER,
        "Monster cell returns 5"
    );
    assert!(
        !reg.can_walk_npc(10, 10),
        "Monster cell must block movement"
    );

    // Check 3x3 dilated neighbor: cell (9, 10) has no npc, but has monster_ref = 1!
    assert_eq!(reg.npc_ref(9, 10), 0);
    assert_eq!(reg.monster_ref(9, 10), 1);
    assert_eq!(
        reg.cell_collision(9, 10),
        COLLISION_MONSTER,
        "Neighbor of monster returns 5 due to 3x3 dilation"
    );
    assert!(
        !reg.can_walk_npc(9, 10),
        "Monster dilation must block movement"
    );

    // Cell (8, 10) is outside the 3x3 footprint
    assert_eq!(reg.cell_collision(8, 10), COLLISION_CLEAR);
    assert!(reg.can_walk_npc(8, 10));

    // Remove monster: verifies clean symmetrical decrement of the 3x3 footprint
    reg.remove_entity(monster_key, NpcKind::Monster, 10, 10);
    assert_eq!(reg.cell_collision(10, 10), COLLISION_CLEAR);
    assert_eq!(reg.cell_collision(9, 10), COLLISION_CLEAR);
}

#[test]
fn region_pool_tracks_orthogonal_neighbour_slots_and_8_neighbour_ids() {
    // Finding A4 Verification
    let mut subworld = KSubWorld::new(1);
    subworld.recenter_window(RegionCoord::new(10, 10));

    let center_reg = subworld.get_region(RegionCoord::new(10, 10)).unwrap();
    assert_eq!(center_reg.origin_mps, (10 * 512, 10 * 1024));

    // 8-neighbor IDs (+0xB8..+0xD4): S, SW, W, NW, N, NE, E, SE
    assert_eq!(center_reg.neighbor_regions[0], RegionCoord::new(10, 11)); // S
    assert_eq!(center_reg.neighbor_regions[1], RegionCoord::new(9, 11)); // SW
    assert_eq!(center_reg.neighbor_regions[2], RegionCoord::new(9, 10)); // W
    assert_eq!(center_reg.neighbor_regions[3], RegionCoord::new(9, 9)); // NW
    assert_eq!(center_reg.neighbor_regions[4], RegionCoord::new(10, 9)); // N
    assert_eq!(center_reg.neighbor_regions[5], RegionCoord::new(11, 9)); // NE
    assert_eq!(center_reg.neighbor_regions[6], RegionCoord::new(11, 10)); // E
    assert_eq!(center_reg.neighbor_regions[7], RegionCoord::new(11, 11)); // SE

    // Orthogonal neighbor slots (+0x98 S, +0xA0 W, +0xA8 N, +0xB0 E)
    // Since all 8 surrounding regions are loaded in the 3x3 window, all 4 slots must be Some(slot)
    assert!(center_reg.neighbor_slots[DIR_SOUTH].is_some());
    assert!(center_reg.neighbor_slots[DIR_WEST].is_some());
    assert!(center_reg.neighbor_slots[DIR_NORTH].is_some());
    assert!(center_reg.neighbor_slots[DIR_EAST].is_some());

    // Corner region (9, 9): its West neighbor (8, 9) is not loaded in the pool -> neighbor_slots[DIR_WEST] == None
    let corner_reg = subworld.get_region(RegionCoord::new(9, 9)).unwrap();
    assert_eq!(corner_reg.neighbor_slots[DIR_WEST], None);
    assert_eq!(corner_reg.neighbor_slots[DIR_NORTH], None);
    assert!(corner_reg.neighbor_slots[DIR_SOUTH].is_some());
    assert!(corner_reg.neighbor_slots[DIR_EAST].is_some());
}

#[test]
fn handover_transactional_rollback_when_target_region_not_active() {
    // Finding A5 Verification (KNpc::MoveOneStep rollback on -1)
    let table = make_test_table();
    let mut world = WorldState::new(table);

    // Active window around (10, 10): rx covers 9..=11, ry covers 9..=11
    world.recenter_region_window(RegionCoord::new(10, 10));

    // Spawn REMOTE entity in (11, 10) at cell (15, 10)
    let mps = WorldMpsCoord::new_2d(11 * 512 + 15 * 32 + 10, 10 * 1024 + 10 * 32 + 10);
    let key = world
        .spawn_from_setting_idx(501, 0x0001_0001, Some((mps.x, mps.y)))
        .expect("Spawn entity");

    let reg_11 = world.get_region(RegionCoord::new(11, 10)).unwrap();
    assert_eq!(reg_11.npc_ref(15, 10), 1);

    // Try moving East into region (12, 10), which is NOT active in the 3x3 window.
    // This is the client movement path (`set_entity_subcell_pos`); the server-snap
    // path is exercised separately in `server_snap_commits_position_when_region_is_not_loaded`.
    let out_of_bounds_mps = WorldMpsCoord::new_2d(12 * 512 + 10, 10 * 1024 + 10 * 32 + 10);
    let result = world.set_entity_subcell_pos(key, mps_to_map(out_of_bounds_mps));

    // Must return RegionNotActive error
    match result {
        Err(WorldError::RegionNotActive(target)) => {
            assert_eq!(target, RegionCoord::new(12, 10));
        }
        other => panic!("Expected RegionNotActive error, got {other:?}"),
    }

    // A5 ROLLBACK INVARIANT:
    // 1. Entity position MUST remain untouched at (11, 10), cell (15, 10)
    let ent = world.get(key).unwrap();
    assert_eq!(ent.spatial.region, RegionCoord::new(11, 10));
    assert_eq!(ent.spatial.cell_x, 15);
    assert_eq!(ent.mps_pos(), mps);

    // 2. Old cell occupancy count in (11, 10) MUST remain 1 (not decremented / leaked)
    let reg_11_after = world.get_region(RegionCoord::new(11, 10)).unwrap();
    assert_eq!(reg_11_after.npc_ref(15, 10), 1);
    assert!(reg_11_after.entities.contains(&key));
}

#[test]
fn add_and_remove_entity_are_symmetric_and_prevent_counter_leaks() {
    // Finding A6 Verification
    let mut reg = KRegion::new(RegionCoord::new(0, 0), 0);
    let key = slotmap::KeyData::from_ffi(1).into();

    // First add: must return true and increment npc_ref
    assert!(reg.add_entity(key, NpcKind::Player, 3, 3));
    assert_eq!(reg.npc_ref(3, 3), 1);
    assert_eq!(reg.entities.len(), 1);

    // Second add with SAME key: must return false and NOT increment npc_ref
    assert!(!reg.add_entity(key, NpcKind::Player, 3, 3));
    assert_eq!(
        reg.npc_ref(3, 3),
        1,
        "Duplicate add must not increment counter"
    );
    assert_eq!(reg.entities.len(), 1);

    // Remove: decrements to 0
    assert!(reg.remove_entity(key, NpcKind::Player, 3, 3));
    assert_eq!(reg.npc_ref(3, 3), 0);
    assert_eq!(reg.entities.len(), 0);

    // Second remove: returns false and does not underflow
    assert!(!reg.remove_entity(key, NpcKind::Player, 3, 3));
    assert_eq!(reg.npc_ref(3, 3), 0);
}

#[test]
fn golden_test_packed_region_id_matches_disassembly() {
    // Finding A7 Verification
    // Ground truth from z_unpacked.exe:
    // - KSubWorld::LoadMap (0x005541F0) unpacks the argument in the block starting
    //   at 0x0055445B: `rx = id & 0xFFFF`, `ry = (id >> 16) & 0xFFFF`.
    // - FUN_005AD3B0 (KRegion::Init) repacks at 0x005AD3D0 (`SHL ECX,0x10`) and
    //   ORs the low 16 bits: `(ry << 16) | (rx & 0xFFFF)`.
    let coord = RegionCoord::new(0x0123, 0x0456);
    let packed = coord.region_id();
    assert_eq!(packed, 0x0456_0123);

    let unpacked = RegionCoord::from_region_id(packed);
    assert_eq!(unpacked.rx, 0x0123);
    assert_eq!(unpacked.ry, 0x0456);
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
        .spawn_from_setting_idx(401, 0x0001_0001, Some((neg_mps.x, neg_mps.y)))
        .expect("Spawn at negative coordinate");

    let ent = world.get(key).unwrap();
    assert_eq!(ent.spatial.region, RegionCoord::new(-1, -1));
    assert_eq!(ent.mps_pos(), neg_mps);

    let reg_neg = world.get_region(RegionCoord::new(-1, -1)).unwrap();
    assert!(reg_neg.entities.contains(&key));
    assert_eq!(reg_neg.npc_ref(ent.spatial.cell_x, ent.spatial.cell_y), 1);
}

#[test]
fn server_snap_commits_position_when_region_is_not_loaded() {
    let table = make_test_table();
    let mut world = WorldState::new(table);
    world.recenter_region_window(RegionCoord::new(10, 10));

    let key = world
        .spawn_from_setting_idx(601, 0x0001_0001, Some((10 * 512 + 10, 10 * 1024 + 10)))
        .unwrap();

    // 0x25 / 0x7E style snap far outside the window: must commit, not be rejected.
    let target = WorldMpsCoord::new_2d(30 * 512 + 10, 30 * 1024 + 10);
    world
        .set_entity_mps_pos(key, target)
        .expect("server snap must commit");

    let (region, slot, cell) = {
        let ent = world.get(key).unwrap();
        (
            ent.spatial.region,
            ent.region_slot,
            (ent.spatial.cell_x, ent.spatial.cell_y),
        )
    };
    assert_eq!(region, RegionCoord::new(30, 30));
    assert_eq!(slot, None, "unloaded destination => detached, not rejected");
    assert_eq!(world.get(key).unwrap().mps_pos(), target);

    // Loading the region re-links the entity at the server position.
    world.recenter_region_window(RegionCoord::new(30, 30));
    let reg = world.get_region(RegionCoord::new(30, 30)).unwrap();
    assert!(reg.entities.contains(&key));
    assert_eq!(reg.npc_ref(cell.0, cell.1), 1);
    assert_eq!(world.get(key).unwrap().region_slot, Some(reg.slot_index()));
}

#[test]
fn spawn_before_region_load_is_relinked_on_recenter() {
    let table = make_test_table();
    let mut world = WorldState::new(table);

    // No window loaded yet: region (20, 20) does not exist.
    let key = world
        .spawn_from_setting_idx(701, 0x0001_0001, Some((20 * 512 + 10, 20 * 1024 + 10)))
        .unwrap();
    assert_eq!(world.get(key).unwrap().region_slot, None);
    assert_eq!(world.entity_count(), 1);

    world.recenter_region_window(RegionCoord::new(20, 20));

    let reg = world.get_region(RegionCoord::new(20, 20)).unwrap();
    assert!(reg.entities.contains(&key));
    let cell = {
        let ent = world.get(key).unwrap();
        (ent.spatial.cell_x, ent.spatial.cell_y)
    };
    assert_eq!(reg.npc_ref(cell.0, cell.1), 1);
    assert_eq!(world.get(key).unwrap().region_slot, Some(reg.slot_index()));
}

#[test]
fn detached_intra_region_move_then_recenter_links_at_new_cell_only() {
    let table = make_test_table();
    let mut world = WorldState::new(table);

    let key = world
        .spawn_from_setting_idx(702, 0x0001_0001, Some((20 * 512, 20 * 1024)))
        .unwrap();
    assert_eq!(world.get(key).unwrap().region_slot, None);

    // Client movement inside an unloaded region is rejected (KNpc::MoveOneStep bail-out).
    assert!(matches!(
        world.set_entity_subcell_pos(key, MapCellCoord::new(RegionCoord::new(20, 20), 1, 0)),
        Err(WorldError::RegionNotActive(_))
    ));

    // Server sync is authoritative: it commits the same-region cell change and stays detached.
    world
        .set_entity_mps_pos(key, WorldMpsCoord::new_2d(20 * 512 + 32, 20 * 1024))
        .expect("server snap inside an unloaded region must commit");
    let spatial = world.get(key).unwrap().spatial;
    assert_eq!((spatial.cell_x, spatial.cell_y), (1, 0));
    assert_eq!(world.get(key).unwrap().region_slot, None);

    // Loading the region links the entity exactly once, at the new cell.
    world.recenter_region_window(RegionCoord::new(20, 20));
    let reg = world.get_region(RegionCoord::new(20, 20)).unwrap();
    assert!(reg.entities.contains(&key));
    assert_eq!(reg.npc_ref(1, 0), 1);
    assert_eq!(
        reg.npc_ref(0, 0),
        0,
        "the old cell must not keep a phantom reference"
    );
}

#[test]
fn invalid_cell_positions_are_rejected() {
    let table = make_test_table();
    let mut world = WorldState::new(table);
    world.recenter_region_window(RegionCoord::new(10, 10));

    let key = world
        .spawn_from_setting_idx(801, 0x0001_0001, Some((10 * 512, 10 * 1024)))
        .unwrap();

    let bad_cell = MapCellCoord::new(RegionCoord::new(10, 10), REGION_CELL_WIDTH, 0);
    assert!(matches!(
        world.set_entity_subcell_pos(key, bad_cell),
        Err(WorldError::InvalidCellPosition { .. })
    ));

    let bad_subcell = MapCellCoord::with_subcell(RegionCoord::new(10, 10), 0, 0, 0x8000, 0);
    assert!(matches!(
        world.set_entity_subcell_pos(key, bad_subcell),
        Err(WorldError::InvalidCellPosition { .. })
    ));

    // Rejected moves must not have touched position or occupancy.
    assert_eq!(
        world.get(key).unwrap().spatial,
        MapCellCoord::new(RegionCoord::new(10, 10), 0, 0)
    );
    let reg = world.get_region(RegionCoord::new(10, 10)).unwrap();
    assert_eq!(reg.npc_ref(0, 0), 1);
}

#[test]
fn set_local_player_rejects_unknown_key() {
    let table = make_test_table();
    let mut world = WorldState::new(table);
    assert!(!world.set_local_player(EntityKey::default()));
    assert_eq!(world.local_player, None);
}

#[test]
fn loaded_region_is_visible_but_not_active_after_shift() {
    let mut subworld = KSubWorld::new(1);
    subworld.recenter_window(RegionCoord::new(10, 10));
    subworld.recenter_window(RegionCoord::new(11, 10));

    assert!(subworld.is_region_loaded(RegionCoord::new(9, 10)));
    assert!(!subworld.is_region_active(RegionCoord::new(9, 10)));
    assert!(subworld.get_region(RegionCoord::new(9, 10)).is_some());
    assert!(subworld
        .get_active_region(RegionCoord::new(9, 10))
        .is_none());
}

#[test]
fn extreme_region_coordinates_do_not_panic() {
    let mut subworld = KSubWorld::new(1);
    let extreme = RegionCoord::new(i32::MAX, i32::MIN);
    subworld.recenter_window(extreme);

    assert!(subworld.is_region_active(extreme));
    let reg = subworld.get_active_region(extreme).unwrap();
    assert_eq!(reg.origin_mps, (i32::MAX, i32::MIN));
}
