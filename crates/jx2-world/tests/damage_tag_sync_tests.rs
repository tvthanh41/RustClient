use jx2_protocol::npc::S2cNpcTagValueSync;
use jx2_protocol::{S2cItemSessionReset, ServerPacket};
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
fn tag_value_sync_assembles_hi16_and_lo16_damage_words() {
    let (mut world, mut sync, local_key) = setup_world();

    // First write 0x0000_0000 (Some(0)) across all four damage bounds.
    let zero_pkt = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 1001,
        pairs: vec![
            (0x24, 0),
            (0x25, 0),
            (0x26, 0),
            (0x27, 0),
            (0x28, 0),
            (0x29, 0),
            (0x2a, 0),
            (0x2b, 0),
        ],
    });
    sync.handle_packet(&mut world, &zero_pkt, 1);
    assert_eq!(
        world.get(local_key).unwrap().effective_damage,
        EffectiveDamageSync {
            outer_min: Some(0),
            outer_max: Some(0),
            inner_min: Some(0),
            inner_max: Some(0),
        }
    );

    // Assemble > 65535 and negative signed i32 values (both HI->LO and LO->HI orders).
    let bounds_pkt = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id: 1001,
        pairs: vec![
            (0x24, 0x0001), // outer_max = 65568
            (0x25, 0x0020),
            (0x27, 0xfffb), // outer_min = -5 (LO first, then HI)
            (0x26, 0xffff),
            (0x28, 0x0002), // inner_max = 131077
            (0x29, 0x0005),
            (0x2a, 0xfffe), // inner_min = -70000 (0xfffe_ee90)
            (0x2b, 0xee90),
        ],
    });
    sync.handle_packet(&mut world, &bounds_pkt, 2);
    assert_eq!(
        world.get(local_key).unwrap().effective_damage,
        EffectiveDamageSync {
            outer_min: Some(-5),
            outer_max: Some(65568),
            inner_min: Some(-70000),
            inner_max: Some(131077),
        }
    );
}

#[test]
fn item_session_reset_clears_local_effective_damage() {
    let (mut world, mut sync, local_key) = setup_world();
    let other_key = spawn_test_entity(&mut world, 2002, false);

    for npc_id in [1001, 2002] {
        let pkt = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id,
            pairs: vec![
                (0x24, 0),
                (0x25, 120),
                (0x26, 0),
                (0x27, 80),
                (0x28, 0),
                (0x29, 60),
                (0x2a, 0),
                (0x2b, 40),
            ],
        });
        sync.handle_packet(&mut world, &pkt, 1);
    }

    let reset_pkt = ServerPacket::ItemSessionReset(S2cItemSessionReset { raw_value: 0 });
    sync.handle_packet(&mut world, &reset_pkt, 2);

    assert_eq!(
        world.get(local_key).unwrap().effective_damage,
        EffectiveDamageSync::default()
    );
    assert_eq!(
        world.get(other_key).unwrap().effective_damage,
        EffectiveDamageSync {
            outer_min: Some(80),
            outer_max: Some(120),
            inner_min: Some(40),
            inner_max: Some(60),
        }
    );
}
