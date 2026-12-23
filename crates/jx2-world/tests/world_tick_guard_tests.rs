use jx2_world::{
    EntityEquipment, FiveElementSeries, MapCellCoord, NpcCommand, NpcDoing, NpcKind,
    NpcTemplateTable, PlayerNormalSyncMirror, RegionCoord, WorldEntity, WorldState,
};

fn create_entity(dw_id: u32, spatial: MapCellCoord, walk_speed: u16) -> WorldEntity {
    WorldEntity {
        key: slotmap::KeyData::default().into(),
        dw_id,
        template_id: 1,
        level: 1,
        sex: 0,
        figure: 0,
        kind: NpcKind::Player,
        series: FiveElementSeries::Metal,
        camp: 0,
        route: 0,
        current_camp: 0,
        name: format!("Entity{dw_id}"),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        stall_name: String::new(),
        secondary_name: String::new(),
        stall_state: 0,
        custom_text_title_enabled: false,
        npc_res_type: "TestRes".into(),
        walk_speed,
        run_speed: 16,
        jump_speed: 20,
        life_percent: 100,
        equipment: EntityEquipment::default(),
        dir: 0,
        knockback_speed: 0,
        map_z: 0,
        stature_offset: 0,
        doing: NpcDoing::Stand,
        cur_frame: 0,
        total_frames: 0,
        action_durations: Default::default(),
        duration_fallbacks: 0,
        target_mps: None,
        spatial,
        region_slot: None,
        last_active_tick: None,
        entity_flags: 0,
        hidden_by_state_flag: false,
        attr_c1: 0,
        attr_c2: 0,
        misc_flags_f0: 0,
        duration_ticks: 0,
        min_flags: Default::default(),
        subworld_index: 0,
        mode_val: 0,
        doing_hint: 0,
        hint_value: 0,
        aux_33dc: 0,
        initial_command_id: 0,
        initial_command_params: [0; 5],
        last_skill_id: 0,
        last_skill_level: 0,
        last_attack_target: None,
        player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
        master: Default::default(),
        linked: Default::default(),
        custom_camp: None,
        relation_byte_210: None,
        relation_mode_211: None,
        relation_submode_212: None,
        tong_name_id: None,
        local_path_finder: Default::default(),
        run_mode: false,
        immobilize_root: false,
        allow_high_speed: false,
        active_cast: None,
        leap: None,
        rush: None,
        cast_seq_counter: 0,
        overhead_feedback: Default::default(),
        effective_damage: Default::default(),
        stat_sync: Default::default(),
        vital_sync: Default::default(),
        quest_marker: None,
        chat_bubble: None,
        reputation: 0,
        charm: 0,
        reborn_hi: 0,
        cultural_hi: 0,
        owned_titles: Vec::new(),
        active_title: None,
        burst_speed_rate: 100,
        ib_gold_coin: 0,
        collection_coin: 0,
        npc_35e0_params: (0, 0, 0),
        player_data_1519c: 0,
        player_data_6668: 0,
        player_data_6674: 0,
        player_field_200: 0,
        npc_flag_3a1c: false,
        npc_field_3a20: 0,
    }
}

#[test]
fn boundary_cross_does_not_double_tick() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, RegionCoord::new(5, 5).region_id(), 0);

    let key = world
        .spawn_entity(create_entity(
            100,
            MapCellCoord::with_subcell(RegionCoord::new(5, 5), 5, 31, 0, 0x7000),
            16,
        ))
        .unwrap();

    assert_eq!(world.get(key).unwrap().region_slot, Some(0));
    assert!(world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 5 * 512 + 5 * 32,
                target_mps_y: 6 * 1024 + 4 * 32,
            },
        )
        .unwrap());

    world.step_single_tick(1);

    let entity = world.get(key).unwrap();
    assert_eq!(entity.spatial.region, RegionCoord::new(5, 6));
    assert_eq!(entity.region_slot, Some(1));
    assert_eq!(entity.last_active_tick, Some(1));
    assert_eq!(entity.cur_frame, 1);
}

#[test]
fn initial_tick_one_activates_fresh_entity_and_same_tick_is_idempotent() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, RegionCoord::new(5, 5).region_id(), 0);

    let key = world
        .spawn_entity(create_entity(
            101,
            MapCellCoord::new(RegionCoord::new(5, 5), 8, 16),
            8,
        ))
        .unwrap();

    world.step_single_tick(1);
    {
        let entity = world.get(key).unwrap();
        assert_eq!(entity.cur_frame, 1);
        assert_eq!(entity.last_active_tick, Some(1));
    }

    world.step_single_tick(1);
    {
        let entity = world.get(key).unwrap();
        assert_eq!(entity.cur_frame, 1);
        assert_eq!(entity.last_active_tick, Some(1));
    }

    world.step_single_tick(2);
    {
        let entity = world.get(key).unwrap();
        assert_eq!(entity.cur_frame, 2);
        assert_eq!(entity.last_active_tick, Some(2));
    }
}

#[test]
fn local_player_activates_once_even_when_crossing_and_recentering() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, RegionCoord::new(5, 5).region_id(), 0);

    let local_key = world
        .spawn_entity(create_entity(
            200,
            MapCellCoord::with_subcell(RegionCoord::new(5, 5), 5, 31, 0, 0x7000),
            16,
        ))
        .unwrap();
    assert!(world.set_local_player(local_key));

    let remote_key = world
        .spawn_entity(create_entity(
            201,
            MapCellCoord::new(RegionCoord::new(5, 6), 5, 10),
            8,
        ))
        .unwrap();

    // Active before crossing (window_9_coords((5, 5))[5]), evicted from the
    // active window when local_player recenters to (5, 6). If active_slots
    // were snapshotted before local_player ran, this entity would tick.
    let evicted_remote_key = world
        .spawn_entity(create_entity(
            202,
            MapCellCoord::new(RegionCoord::new(5, 4), 5, 10),
            8,
        ))
        .unwrap();
    assert!(world.subworld.is_region_active(RegionCoord::new(5, 4)));

    // Outside (5, 5)'s 3x3 window before crossing, relinked into the active
    // window when local_player recenters to (5, 6). Only activates on this tick
    // if local_player runs and recenters before active_slots is snapshotted.
    let newly_entered_key = world
        .spawn_entity(create_entity(
            203,
            MapCellCoord::new(RegionCoord::new(5, 7), 5, 10),
            8,
        ))
        .unwrap();
    assert_eq!(world.get(newly_entered_key).unwrap().region_slot, None);

    assert!(world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: 5 * 512 + 5 * 32,
                target_mps_y: 6 * 1024 + 4 * 32,
            },
        )
        .unwrap());

    world.step_single_tick(1);

    let local = world.get(local_key).unwrap();
    assert_eq!(local.spatial.region, RegionCoord::new(5, 6));
    assert_eq!(local.cur_frame, 1);
    assert_eq!(local.last_active_tick, Some(1));
    assert_eq!(world.subworld.center_region, Some(RegionCoord::new(5, 6)));
    assert!(!world.subworld.is_region_active(RegionCoord::new(5, 4)));
    assert!(world.subworld.is_region_active(RegionCoord::new(5, 7)));

    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.cur_frame, 1);
    assert_eq!(remote.last_active_tick, Some(1));

    let evicted_remote = world.get(evicted_remote_key).unwrap();
    assert_eq!(evicted_remote.cur_frame, 0);
    assert_eq!(evicted_remote.last_active_tick, None);

    let newly_entered = world.get(newly_entered_key).unwrap();
    assert_eq!(newly_entered.cur_frame, 1);
    assert_eq!(newly_entered.last_active_tick, Some(1));
    assert!(newly_entered.region_slot.is_some());
}

#[test]
fn inactive_pool_and_detached_entities_are_not_activated() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, RegionCoord::new(5, 5).region_id(), 0);

    let pool_key = world
        .spawn_entity(create_entity(
            300,
            MapCellCoord::new(RegionCoord::new(5, 5), 4, 8),
            8,
        ))
        .unwrap();

    world.recenter_region_window(RegionCoord::new(7, 5));
    assert!(world.subworld.is_region_loaded(RegionCoord::new(5, 5)));
    assert!(!world.subworld.is_region_active(RegionCoord::new(5, 5)));

    let detached_key = world
        .spawn_entity(create_entity(
            301,
            MapCellCoord::new(RegionCoord::new(20, 20), 4, 8),
            8,
        ))
        .unwrap();
    assert_eq!(world.get(detached_key).unwrap().region_slot, None);

    world.step_single_tick(1);

    let pool_entity = world.get(pool_key).unwrap();
    assert_eq!(pool_entity.cur_frame, 0);
    assert_eq!(pool_entity.last_active_tick, None);

    let detached_entity = world.get(detached_key).unwrap();
    assert_eq!(detached_entity.cur_frame, 0);
    assert_eq!(detached_entity.last_active_tick, None);
}

#[test]
fn unloaded_boundary_stop_does_not_abort_sibling_activation() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, RegionCoord::new(5, 5).region_id(), 0);

    let edge_key = world
        .spawn_entity(create_entity(
            400,
            MapCellCoord::new(RegionCoord::new(4, 4), 0, 0),
            16,
        ))
        .unwrap();
    // Same-region sibling spawned after edge_key in (4, 4) (active_window[4]).
    let same_region_sibling_key = world
        .spawn_entity(create_entity(
            401,
            MapCellCoord::new(RegionCoord::new(4, 4), 8, 16),
            8,
        ))
        .unwrap();
    // Earlier-slot sibling in (5, 5) (active_window[0]).
    let sibling_key = world
        .spawn_entity(create_entity(
            402,
            MapCellCoord::new(RegionCoord::new(5, 5), 8, 16),
            8,
        ))
        .unwrap();
    // Later-slot sibling in (6, 6) (active_window[8], visited after (4, 4)).
    let later_slot_sibling_key = world
        .spawn_entity(create_entity(
            403,
            MapCellCoord::new(RegionCoord::new(6, 6), 8, 16),
            8,
        ))
        .unwrap();

    assert!(world
        .send_command(
            edge_key,
            NpcCommand::Walk {
                target_mps_x: 3 * 512 + 12 * 32,
                target_mps_y: 4 * 1024,
            },
        )
        .unwrap());

    world.step_single_tick(1);

    let edge_entity = world.get(edge_key).unwrap();
    assert_eq!(edge_entity.doing, NpcDoing::Stand);
    assert_eq!(edge_entity.last_active_tick, Some(1));

    let same_region_sibling = world.get(same_region_sibling_key).unwrap();
    assert_eq!(same_region_sibling.cur_frame, 1);
    assert_eq!(same_region_sibling.last_active_tick, Some(1));

    let sibling_entity = world.get(sibling_key).unwrap();
    assert_eq!(sibling_entity.cur_frame, 1);
    assert_eq!(sibling_entity.last_active_tick, Some(1));

    let later_slot_sibling = world.get(later_slot_sibling_key).unwrap();
    assert_eq!(later_slot_sibling.cur_frame, 1);
    assert_eq!(later_slot_sibling.last_active_tick, Some(1));
}
