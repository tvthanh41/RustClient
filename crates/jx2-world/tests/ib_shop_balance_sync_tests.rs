use jx2_protocol::npc::S2cNpcTagValueSync;
use jx2_protocol::ServerPacket;
use jx2_world::{
    EffectiveDamageSync, EntityEquipment, EntityKey, FiveElementSeries, MapCellCoord, NpcDoing,
    NpcKind, NpcTemplateTable, PlayerNormalSyncMirror, RegionCoord, WorldEntity, WorldState,
    WorldSyncHandler,
};

fn spawn_test_entity(world: &mut WorldState, dw_id: u32, is_local: bool) -> EntityKey {
    let entity = WorldEntity {
        key: EntityKey::default(),
        dw_id,
        template_id: 1,
        level: 10,
        sex: 1,
        figure: 0,
        kind: NpcKind::Player,
        series: FiveElementSeries::Metal,
        camp: 1,
        route: 0,
        current_camp: 1,
        name: format!("Entity-{dw_id}"),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        stall_name: String::new(),
        secondary_name: String::new(),
        stall_state: 0,
        custom_text_title_enabled: false,
        npc_res_type: String::new(),
        walk_speed: 6,
        run_speed: 12,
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
        spatial: MapCellCoord::default(),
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
        effective_damage: EffectiveDamageSync::default(),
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
    };
    let key = world.spawn_entity(entity).expect("spawn test entity");
    if is_local {
        world.local_player = Some(key);
    }
    key
}

fn setup_world() -> (WorldState, WorldSyncHandler, EntityKey) {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    let local_key = spawn_test_entity(&mut world, 1001, true);
    (world, WorldSyncHandler::new(), local_key)
}

#[test]
fn s2c_0x34_0x59_0x5a_merges_ib_gold_coin_lo_hi_in_both_orders() {
    let mut unbound = WorldState::new(NpcTemplateTable::empty());
    unbound.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    assert_eq!(unbound.local_ib_gold_coin(), 0);

    let (mut world, mut sync, local_key) = setup_world();

    let lo_then_hi = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 1001,
        pairs: vec![(0x59, 0x3456), (0x5a, 0x1200)],
    });
    sync.handle_packet(&mut world, &lo_then_hi, 1);
    assert_eq!(world.local_ib_gold_coin(), 0x1200_3456);

    let hi_first = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 1001,
        pairs: vec![(0x5a, 0x0002)],
    });
    sync.handle_packet(&mut world, &hi_first, 2);
    assert_eq!(world.local_ib_gold_coin(), 0x0002_3456);

    let lo_second = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 1001,
        pairs: vec![(0x59, 0x0001)],
    });
    sync.handle_packet(&mut world, &lo_second, 3);
    assert_eq!(world.local_ib_gold_coin(), 0x0002_0001);

    assert_eq!(world.entity_attr(local_key, 0x1_0059), None);
    assert_eq!(world.entity_attr(local_key, 0x1_005a), None);
}

#[test]
fn s2c_0x34_0x5b_0x5c_merges_collection_coin_lo_hi_in_both_orders() {
    let (mut world, mut sync, local_key) = setup_world();

    let hi_then_lo = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 1001,
        pairs: vec![(0x5c, 0x00ab), (0x5b, 0xcdef)],
    });
    sync.handle_packet(&mut world, &hi_then_lo, 1);
    assert_eq!(world.local_collection_coin(), 0x00ab_cdef);

    let lo_update = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 1001,
        pairs: vec![(0x5b, 0x0000)],
    });
    sync.handle_packet(&mut world, &lo_update, 2);
    assert_eq!(world.local_collection_coin(), 0x00ab_0000);

    assert_eq!(world.entity_attr(local_key, 0x1_005b), None);
    assert_eq!(world.entity_attr(local_key, 0x1_005c), None);
}

#[test]
fn s2c_0x34_0x59_to_0x5c_ignored_for_non_local_entity() {
    let (mut world, mut sync, _local_key) = setup_world();
    let other_key = spawn_test_entity(&mut world, 2002, false);

    let pkt = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 2002,
        pairs: vec![
            (0x59, 0x1111),
            (0x5a, 0x2222),
            (0x5b, 0x3333),
            (0x5c, 0x4444),
        ],
    });
    sync.handle_packet(&mut world, &pkt, 1);

    let other = world.get(other_key).expect("other entity present");
    assert_eq!(other.ib_gold_coin, 0);
    assert_eq!(other.collection_coin, 0);
    for tag in 0x59u32..=0x5c {
        assert_eq!(world.entity_attr(other_key, 0x1_0000 + tag), None);
    }
}
