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
        kind: if is_local {
            NpcKind::Player
        } else {
            NpcKind::Monster
        },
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
fn s2c_0x34_extra_slots_0x0b_0x0c_0x0d_and_clamping() {
    let (mut world, mut sync, local_key) = setup_world();

    let pkt = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 1001,
        pairs: vec![
            (0x0b, 0x0111),
            (0x0b, (1 << 12) | 0x0222),
            (0x0b, (5 << 12) | 0x0333), // clamps to slot 0
            (0x0c, 0x0444),
            (0x0c, (1 << 12) | 0x0555),
            (0x0c, (5 << 12) | 0x0666), // clamps to slot 2
            (0x0d, 0x0777),
            (0x0d, (1 << 12) | 0x0888),
            (0x0d, (5 << 12) | 0x0999), // clamps to slot 4
        ],
    });
    sync.handle_packet(&mut world, &pkt, 1);

    assert_eq!(
        world.get(local_key).unwrap().equipment.extra_slots,
        [0x0333, 0x0222, 0x0666, 0x0555, 0x0999, 0x0888]
    );
}

#[test]
fn s2c_0x34_unmapped_attrs_0x1b_0x2d_0x2e_and_noop_0x7e_0x7f() {
    let (mut world, mut sync, local_key) = setup_world();

    let pkt = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 1001,
        pairs: vec![
            (0x1b, 0xfe05),
            (0x2d, (-7i16) as u16),
            (0x2e, 300),
            (0x70, 15),
            (0x7e, 0x1234),
            (0x7f, 0x5678),
        ],
    });
    sync.handle_packet(&mut world, &pkt, 1);

    assert_eq!(world.entity_attr(local_key, 0x04), Some(-2));
    assert_eq!(world.entity_attr(local_key, 0x03), Some(5));
    assert_eq!(world.entity_attr(local_key, 0x50), Some(-7));
    assert_eq!(world.entity_attr(local_key, 0xc3), Some(300));
    assert_eq!(world.entity_attr(local_key, 0x18a), Some(15));
    assert_eq!(world.entity_attr(local_key, 0x1_007e), None);
    assert_eq!(world.entity_attr(local_key, 0x1_007f), None);
}

#[test]
fn s2c_0x34_nine_typed_fields_and_local_gate() {
    let (mut world, mut sync, local_key) = setup_world();
    let npc_key = spawn_test_entity(&mut world, 2002, false);

    let typed_pairs = vec![
        (0x41, 0x1abc),
        (0x46, 0x1234),
        (0x47, 0x5678),
        (0x5f, 0xabcd),
        (0x60, 0xef01),
        (0x61, 0x0042),
        (0x69, (-9i16) as u16),
        (0x80, 1),
        (0x81, (-12i16) as u16),
    ];

    for npc_id in [1001, 2002] {
        let pkt = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id,
            pairs: typed_pairs.clone(),
        });
        sync.handle_packet(&mut world, &pkt, 1);
    }

    let local = world.get(local_key).unwrap();
    assert_eq!(local.npc_35e0_params, (0, 0x02bc, 3));
    assert_eq!(local.player_data_1519c, 0x1234_5678);
    assert_eq!(local.player_data_6668, 0xabcd_ef01);
    assert_eq!(local.player_data_6674, 0x0042);
    assert_eq!(local.player_field_200, -9);
    assert!(local.npc_flag_3a1c);
    assert_eq!(local.npc_field_3a20, -12);

    let npc = world.get(npc_key).unwrap();
    assert_eq!(npc.npc_35e0_params, (0, 0x02bc, 3));
    assert_eq!(npc.player_data_1519c, 0);
    assert_eq!(npc.player_data_6668, 0);
    assert_eq!(npc.player_data_6674, 0);
    assert_eq!(npc.player_field_200, 0);
    assert!(npc.npc_flag_3a1c);
    assert_eq!(npc.npc_field_3a20, -12);

    // Verify 0x80 transitions back to false on 0.
    for npc_id in [1001, 2002] {
        let pkt = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id,
            pairs: vec![(0x80, 0)],
        });
        sync.handle_packet(&mut world, &pkt, 2);
    }
    assert!(!world.get(local_key).unwrap().npc_flag_3a1c);
    assert!(!world.get(npc_key).unwrap().npc_flag_3a1c);

    for tag in [0x41u16, 0x46, 0x47, 0x5f, 0x60, 0x61, 0x69, 0x80, 0x81] {
        let attr_id = 0x1_0000 + u32::from(tag);
        assert_eq!(world.entity_attr(local_key, attr_id), None);
        assert_eq!(world.entity_attr(npc_key, attr_id), None);
    }
}
