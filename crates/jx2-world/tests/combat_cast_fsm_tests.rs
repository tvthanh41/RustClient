use jx2_protocol::npc::{
    NpcCommandKind, PackedNpcPosition, S2cNpcCommandSync, S2cNpcDeathSync, S2cNpcNormalSync,
    S2cNpcTagValueSync,
};
use jx2_protocol::{ServerPacket, WireAttackTarget};
use jx2_world::{
    ActiveCastState, CastReleaseEvent, EntityEquipment, EntityKey, FiveElementSeries, MapCellCoord,
    NpcCommand, NpcDoing, NpcKind, NpcTemplateTable, PlayerNormalSyncMirror, RegionCoord,
    RushState, SkillTable, WorldEntity, WorldState, WorldSyncHandler,
};

fn create_cast_world() -> (WorldState, EntityKey) {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    let entity = WorldEntity {
        key: EntityKey::default(),
        dw_id: 1001,
        template_id: 1,
        level: 10,
        sex: 1,
        figure: 0,
        kind: NpcKind::Player,
        series: FiveElementSeries::Metal,
        camp: 1,
        route: 0,
        current_camp: 1,
        name: "Caster".into(),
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
        walk_speed: 8,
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
    };
    let key = world.spawn_entity(entity).expect("spawn caster");
    world.local_player = Some(key);
    (world, key)
}

#[test]
fn active_cast_transitions_attack_to_cast_at_release_and_stand_on_completion() {
    let (mut world, key) = create_cast_world();
    let target = WireAttackTarget::GroundMps { x: 1024, y: 2048 };
    let cast = ActiveCastState {
        skill_id: 101,
        skill_level: 3,
        target,
        release_frame: 3,
        total_frames: 6,
        released: false,
        cooldown_delay_ticks: 10,
        cast_seq: 1,
        chain_depth: 0,
    };

    let entity = world.get_mut(key).expect("caster exists");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: 1024,
        target_y: 2048,
        frames: Some(6),
    }));
    entity.active_cast = Some(cast);

    // Ticks 1..=2: remain in Attack, no release event, no cooldown, no HP mutation.
    for tick in 1..=2 {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
        assert_eq!(world.cooldowns.action_deadline(101), None);
        let e = world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Attack);
        assert_eq!(e.cur_frame, tick as u32);
        assert_eq!(e.life_percent, 100);
    }

    // Tick 3: release_frame reached -> Attack -> Cast, emit 1 CastReleaseEvent (cooldown is recorded at cast entry, not on release).
    world.step_single_tick(3);
    assert_eq!(world.current_tick, 3);
    let events = world.drain_cast_release_events();
    assert_eq!(
        events,
        vec![CastReleaseEvent {
            caster_dw_id: 1001,
            skill_id: 101,
            skill_level: 3,
            target,
            tick: 3,
        }]
    );
    assert_eq!(world.cooldowns.action_deadline(101), None);
    let e = world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Cast);
    assert_eq!(e.cur_frame, 3);
    assert!(e.active_cast.is_some_and(|c| c.released));
    assert_eq!(e.life_percent, 100);

    // Ticks 4..=5: remain in Cast, no duplicate release events.
    for tick in 4..=5 {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
        let e = world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Cast);
        assert_eq!(e.cur_frame, tick as u32);
        assert_eq!(e.life_percent, 100);
    }

    // Tick 6: total_frames reached -> Cast -> Stand, active_cast cleared.
    world.step_single_tick(6);
    assert!(world.drain_cast_release_events().is_empty());
    let e = world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.cur_frame, 0);
    assert_eq!(e.total_frames, 0);
    assert_eq!(e.active_cast, None);
    assert_eq!(e.life_percent, 100);
}

#[test]
fn active_cast_release_at_final_frame_releases_and_completes_to_stand() {
    let (mut world, key) = create_cast_world();
    let target = WireAttackTarget::EntityId(2002);
    let entity = world.get_mut(key).expect("caster exists");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: 512,
        target_y: 512,
        frames: Some(3),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id: 202,
        skill_level: 1,
        target,
        release_frame: 3,
        total_frames: 3,
        released: false,
        cooldown_delay_ticks: 5,
        cast_seq: 1,
        chain_depth: 0,
    });

    world.step_single_tick(1);
    world.step_single_tick(2);
    assert!(world.drain_cast_release_events().is_empty());

    world.step_single_tick(3);
    let events = world.drain_cast_release_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].skill_id, 202);
    assert_eq!(events[0].tick, 3);

    let e = world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.active_cast, None);
    assert_eq!(e.life_percent, 100);
}

#[test]
fn hurt_interrupts_active_cast_and_suppresses_release_event() {
    let (mut world, key) = create_cast_world();
    let target = WireAttackTarget::GroundMps { x: 1024, y: 2048 };
    let entity = world.get_mut(key).expect("caster exists");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: 1024,
        target_y: 2048,
        frames: Some(6),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id: 101,
        skill_level: 3,
        target,
        release_frame: 3,
        total_frames: 6,
        released: false,
        cooldown_delay_ticks: 10,
        cast_seq: 1,
        chain_depth: 0,
    });

    world.step_single_tick(1);
    world.step_single_tick(2);
    assert!(world.drain_cast_release_events().is_empty());

    // Interrupt with NpcCommand::Hurt at tick 2.
    let interrupted = world
        .get_mut(key)
        .unwrap()
        .apply_command(NpcCommand::Hurt { frames: 2 });
    assert!(interrupted);
    assert_eq!(world.get(key).unwrap().active_cast, None);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Hurt);

    // Subsequent ticks must emit zero CastReleaseEvents and never mutate HP.
    world.step_single_tick(3);
    world.step_single_tick(4);
    assert!(world.drain_cast_release_events().is_empty());
    assert_eq!(world.cooldowns.action_deadline(101), None);
    let e = world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.active_cast, None);
    assert_eq!(e.life_percent, 100);
}

#[test]
fn sync_world_clears_pending_cast_release_events_across_map_transition() {
    let (mut world, key) = create_cast_world();
    let target = WireAttackTarget::GroundMps { x: 1024, y: 2048 };
    let entity = world.get_mut(key).expect("caster exists");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: 1024,
        target_y: 2048,
        frames: Some(6),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id: 101,
        skill_level: 3,
        target,
        release_frame: 2,
        total_frames: 6,
        released: false,
        cooldown_delay_ticks: 10,
        cast_seq: 1,
        chain_depth: 0,
    });

    world.step_single_tick(1);
    world.step_single_tick(2);

    // Leave the emitted CastReleaseEvent undrained across a map transition (S2cSyncWorld 0x22).
    world.sync_world(1, RegionCoord::new(10, 10).region_id(), 0);
    assert!(world.drain_cast_release_events().is_empty());
}

#[test]
fn npc_normal_sync_update_clears_active_cast_and_suppresses_spurious_release() {
    let (mut world, key) = create_cast_world();
    let mut handler = WorldSyncHandler::new();
    let target = WireAttackTarget::GroundMps { x: 1024, y: 2048 };
    let entity = world.get_mut(key).expect("caster exists");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: 1024,
        target_y: 2048,
        frames: Some(6),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id: 101,
        skill_level: 3,
        target,
        release_frame: 3,
        total_frames: 6,
        released: false,
        cooldown_delay_ticks: 10,
        cast_seq: 1,
        chain_depth: 0,
    });

    world.step_single_tick(1);
    world.step_single_tick(2);
    assert!(world.drain_cast_release_events().is_empty());

    // Duplicate 0x24 update overwrites doing (state_byte = 7 -> Attack) and resets cur_frame = 0.
    // Stale active_cast must be cleared so it cannot re-fire on subsequent ticks.
    let update = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: 1001,
        position: PackedNpcPosition {
            mps_x: 256,
            mps_y: 256,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind: 5,
        series: 0,
        state_byte: 7,
        camp: 1,
        name: "Caster".to_string(),
        ..Default::default()
    }));
    handler.handle_packet(&mut world, &update, 2);

    let e = world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Attack);
    assert_eq!(e.cur_frame, 0);
    assert_eq!(e.active_cast, None);

    for tick in 3..=8 {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
    }
    assert_eq!(world.cooldowns.action_deadline(101), None);
}

#[test]
fn detached_death_sync_resets_to_on_stand_and_clears_active_cast() {
    let (mut world, local_key) = create_cast_world();
    let mut handler = WorldSyncHandler::new();
    let target = WireAttackTarget::GroundMps { x: 1024, y: 2048 };

    // 1. Detached local player receiving 0x2a S2cNpcDeathSync.
    {
        let entity = world.get_mut(local_key).expect("local caster exists");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 1024,
            target_y: 2048,
            frames: Some(6),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 101,
            skill_level: 2,
            target,
            release_frame: 3,
            total_frames: 6,
            released: false,
            cooldown_delay_ticks: 10,
            cast_seq: 1,
            chain_depth: 0,
        });
        entity.region_slot = None;
    }

    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync { id: 1001, param: 0 }),
        2,
    );
    let local = world.get(local_key).unwrap();
    assert_eq!(local.doing, NpcDoing::None);
    assert_eq!(local.active_cast, None);

    // 2. Detached remote entity receiving 0x26 cmd 0x08 (Death).
    let mut remote_template = local.clone();
    remote_template.dw_id = 2002;
    remote_template.name = "RemoteCaster".into();
    remote_template.region_slot = None;
    let remote_key = world.spawn_entity(remote_template).expect("spawn remote");
    {
        let remote = world.get_mut(remote_key).unwrap();
        assert!(remote.apply_command(NpcCommand::Attack {
            target_x: 1024,
            target_y: 2048,
            frames: Some(6),
        }));
        remote.active_cast = Some(ActiveCastState {
            skill_id: 202,
            skill_level: 1,
            target,
            release_frame: 3,
            total_frames: 6,
            released: false,
            cooldown_delay_ticks: 5,
            cast_seq: 1,
            chain_depth: 0,
        });
        remote.region_slot = None;
    }

    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Death,
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
        2,
    );
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.doing, NpcDoing::None);
    assert_eq!(remote.active_cast, None);

    for tick in 3..=6 {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
    }
}

#[test]
fn reset_entity_to_stand_clears_active_cast() {
    let (mut world, key) = create_cast_world();
    let target = WireAttackTarget::GroundMps { x: 1024, y: 2048 };
    let entity = world.get_mut(key).expect("caster exists");
    entity.doing = NpcDoing::Walk;
    entity.target_mps = Some((1024, 2048));
    entity.immobilize_root = true;
    entity.active_cast = Some(ActiveCastState {
        skill_id: 101,
        skill_level: 1,
        target,
        release_frame: 1,
        total_frames: 3,
        released: false,
        cooldown_delay_ticks: 5,
        cast_seq: 1,
        chain_depth: 0,
    });

    world.step_single_tick(1);
    let e = world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.active_cast, None);
    assert!(world.drain_cast_release_events().is_empty());
}

fn spawn_remote_npc_via_sync(
    world: &mut WorldState,
    handler: &mut WorldSyncHandler,
    dw_id: u32,
) -> EntityKey {
    let spawn = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: dw_id,
        position: PackedNpcPosition {
            mps_x: 320,
            mps_y: 320,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind: 0,
        series: 0,
        state_byte: 1,
        camp: 2,
        name: format!("Remote{dw_id}"),
        ..Default::default()
    }));
    handler.handle_packet(world, &spawn, 0);
    world.get_by_dw_id(dw_id).expect("remote npc spawned")
}

#[test]
fn inbound_s2c_attack_populates_active_cast_and_scales_action_rate() {
    let (mut world, _local_key) = create_cast_world();
    world.skills = SkillTable::parse(
        b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tBurstTime\tAnkyloseTime\n\
          101\tSkill101\t1\t10\t10\t20\t4\n\
          102\tSkill102\t1\t10\t10\t2\t0\n",
    );
    let mut handler = WorldSyncHandler::new();
    let remote_key = spawn_remote_npc_via_sync(&mut world, &mut handler, 2002);

    // 1. 100% speed: wire byte 10 -> action_rate = 10 * 10 = 100 -> release_frame = 20, total = 24.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: 1001,
            param_z: (3 << 16) | 101,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }),
        0,
    );
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.doing, NpcDoing::Attack);
    assert_eq!(
        remote.active_cast,
        Some(ActiveCastState {
            skill_id: 101,
            skill_level: 3,
            target: WireAttackTarget::EntityId(1001),
            release_frame: 20,
            total_frames: 24,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        })
    );

    for tick in 1..20 {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
        assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Attack);
    }

    world.step_single_tick(20);
    assert_eq!(
        world.drain_cast_release_events(),
        vec![CastReleaseEvent {
            caster_dw_id: 2002,
            skill_id: 101,
            skill_level: 3,
            target: WireAttackTarget::EntityId(1001),
            tick: 20,
        }]
    );
    assert_eq!(world.cooldowns.action_deadline(101), None);
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.doing, NpcDoing::Cast);
    assert_eq!(remote.cur_frame, 20);
    assert!(remote.active_cast.is_some_and(|c| c.released));

    for tick in 21..24 {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
        assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Cast);
    }

    world.step_single_tick(24);
    assert!(world.drain_cast_release_events().is_empty());
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.doing, NpcDoing::Stand);
    assert_eq!(remote.active_cast, None);
    assert_eq!(remote.life_percent, 100);

    // 2. 200% speed: wire byte 20 -> action_rate = 200 -> release_frame = 20 * 100 / 200 = 10.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: 400,
            param_y: 500,
            param_z: (2 << 16) | 101,
            extra: 0,
            skill_params: Some((20 << 16, 0)),
        }),
        24,
    );
    let cast_fast = world
        .get(remote_key)
        .unwrap()
        .active_cast
        .expect("200% active_cast");
    assert_eq!(cast_fast.release_frame, 10);
    assert_eq!(cast_fast.total_frames, 12);
    for tick in 25..=33 {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
    }
    world.step_single_tick(34);
    assert_eq!(world.drain_cast_release_events().len(), 1);
    assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Cast);
    for tick in 35..=36 {
        world.step_single_tick(tick);
    }
    assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(remote_key).unwrap().active_cast, None);

    // 3. 50% speed: wire byte 5 -> action_rate = 50 -> release_frame = 20 * 100 / 50 = 40, ankylose = 8.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: 400,
            param_y: 500,
            param_z: (1 << 16) | 101,
            extra: 0,
            skill_params: Some((5 << 16, 0)),
        }),
        36,
    );
    let cast_slow = world
        .get(remote_key)
        .unwrap()
        .active_cast
        .expect("50% active_cast");
    assert_eq!(cast_slow.release_frame, 40);
    assert_eq!(cast_slow.total_frames, 48);
    for tick in 37..=84 {
        world.step_single_tick(tick);
    }
    assert_eq!(world.drain_cast_release_events().len(), 1);
    assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(remote_key).unwrap().active_cast, None);

    // 4. High speed clamps release_frame to >= 1 and AnkyloseTime == 0 yields total_frames == release_frame.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: 400,
            param_y: 500,
            param_z: (1 << 16) | 102,
            extra: 0,
            skill_params: Some((255 << 16, 0)),
        }),
        84,
    );
    let cast_clamped = world
        .get(remote_key)
        .unwrap()
        .active_cast
        .expect("clamped active_cast");
    assert_eq!(cast_clamped.release_frame, 1);
    assert_eq!(cast_clamped.total_frames, 1);
    world.step_single_tick(85);
    assert_eq!(world.drain_cast_release_events().len(), 1);
    assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(remote_key).unwrap().active_cast, None);

    // 5. action_rate == 0 (no div-by-zero) falls back to unscaled burst_time + ankylose_time.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: 400,
            param_y: 500,
            param_z: (1 << 16) | 101,
            extra: 0,
            skill_params: Some((0, 0)),
        }),
        85,
    );
    let cast_zero_rate = world
        .get(remote_key)
        .unwrap()
        .active_cast
        .expect("action_rate == 0 active_cast");
    assert_eq!(cast_zero_rate.release_frame, 20);
    assert_eq!(cast_zero_rate.total_frames, 24);
    for tick in 86..105 {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
    }
    world.step_single_tick(105);
    assert_eq!(world.drain_cast_release_events().len(), 1);
    assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Cast);
    for tick in 106..=109 {
        world.step_single_tick(tick);
    }
    assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(remote_key).unwrap().active_cast, None);
}

#[test]
fn inbound_s2c_attack_skips_active_cast_when_skill_id_zero_or_rejected() {
    let (mut world, _local_key) = create_cast_world();
    world.skills = SkillTable::parse(
        b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tBurstTime\n\
          101\tSkill101\t1\t10\t10\t20\n",
    );
    let mut handler = WorldSyncHandler::new();
    let remote_key = spawn_remote_npc_via_sync(&mut world, &mut handler, 2002);

    // 1. decoded.skill_id == 0 enters Attack without attaching ActiveCastState or emitting releases.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: 1001,
            param_z: 0,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }),
        0,
    );
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.doing, NpcDoing::Attack);
    assert_eq!(remote.active_cast, None);
    let frames = remote.total_frames.max(1);
    for tick in 1..=u64::from(frames) {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
    }
    assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Stand);

    // 2. Rejected Attack while Hurt leaves active_cast == None.
    let tick_base = u64::from(frames);
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Hurt,
            param_x: 0,
            param_y: 4,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
        tick_base,
    );
    assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Hurt);

    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: 1001,
            param_z: (1 << 16) | 101,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }),
        tick_base,
    );
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.doing, NpcDoing::Hurt);
    assert_eq!(remote.active_cast, None);
    for tick in (tick_base + 1)..=(tick_base + 10) {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
    }

    // 3. Rejected Attack while Death leaves active_cast == None.
    let tick_death = tick_base + 10;
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Death,
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
        tick_death,
    );
    assert_eq!(world.get(remote_key).unwrap().doing, NpcDoing::Death);

    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: 1001,
            param_z: (1 << 16) | 101,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }),
        tick_death,
    );
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.doing, NpcDoing::Death);
    assert_eq!(remote.active_cast, None);
    for tick in (tick_death + 1)..=(tick_death + 10) {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
    }
}

#[test]
fn s2c_0x34_tag_0x63_clears_matching_style1_cooldowns() {
    let (mut world, local_key) = create_cast_world();
    // Parse Style1 directly from skills.txt (and check missing/empty Style1 defaults to 0).
    // Intentionally set Type (`skill_type`) to values in different bitmask buckets than Style1
    // so filtering on `skill_type` instead of `style1` would fail.
    let parsed = SkillTable::parse(
        b"ID\tName\tType\tStyle1\tMaxLevel\tMaxExpandLevel\n\
          101\tBit0\t18\t2\t10\t10\n\
          102\tBit1\t2\t10\t10\t10\n\
          103\tBit2\t10\t17\t10\t10\n\
          104\tBit3\t17\t18\t10\t10\n\
          105\tBlankStyle\t18\t\t10\t10\n",
    );
    assert_eq!(parsed.get(101).unwrap().style1, 2);
    assert_eq!(parsed.get(105).unwrap().style1, 0);
    world.skills = parsed;

    for skill_id in [101, 102, 103, 104, 105] {
        world.cooldowns.record_cooldown(skill_id, 10, 0, 20, 0, 0);
    }

    let mut handler = WorldSyncHandler::default();
    // Clear bit 0 (Style1 0..=7) and bit 2 (Style1 16, 17, 19) -> clears 101, 103, 105; keeps 102, 104.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x63, 0x05)],
        }),
        11,
    );
    assert_eq!(
        world.cooldowns.remaining_ticks(101, 11, &world.skill_mutex),
        0
    );
    assert_eq!(
        world.cooldowns.remaining_ticks(103, 11, &world.skill_mutex),
        0
    );
    assert_eq!(
        world.cooldowns.remaining_ticks(105, 11, &world.skill_mutex),
        0
    );
    assert_eq!(
        world.cooldowns.remaining_ticks(102, 11, &world.skill_mutex),
        19
    );
    assert_eq!(
        world.cooldowns.remaining_ticks(104, 11, &world.skill_mutex),
        19
    );

    // Clear bit 1 (Style1 8..=13) and bit 3 (Style1 18) -> clears 102 and 104.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x63, 0x0a)],
        }),
        12,
    );
    assert_eq!(
        world.cooldowns.remaining_ticks(102, 12, &world.skill_mutex),
        0
    );
    assert_eq!(
        world.cooldowns.remaining_ticks(104, 12, &world.skill_mutex),
        0
    );
    assert!(world.get(local_key).is_some());
}

#[test]
fn s2c_0x26_apply_attack_cast_state_resolves_lua_interval_for_local_and_zero_for_remote() {
    use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
    use jx2_protocol::S2cSyncWorld;
    use jx2_vfs::{FindFileMode, VirtualFileSystem};
    use jx2_world::WorldSimulation;
    use std::fs;
    use std::sync::Arc;

    let temp_root =
        std::env::temp_dir().join(format!("jx2_cast_fsm_s2c_0x26_{}", std::process::id()));
    if temp_root.exists() {
        let _ = fs::remove_dir_all(&temp_root);
    }
    let write_file = |rel: &str, bytes: &[u8]| {
        let path = temp_root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&path, bytes).expect("write temp file");
    };
    write_file("settings/npcs.txt", b"Name\tKind\n");
    write_file(
        "settings/player/player_setting.ini",
        b"[Main]\nWalk=6\nRun=12\n",
    );
    write_file(
        "settings/npcres/character_name_color.ini",
        b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n",
    );
    for npcres_file in [
        "settings/npcres/人物类型.txt",
        "settings/npcres/普通npc资源.txt",
        "settings/npcres/普通npc资源信息.txt",
        "settings/npcres/基本动作表.txt",
        "settings/npcres/武器图形类型表.txt",
        "settings/npcres/无坐骑行为关联表.txt",
        "settings/npcres/有坐骑行为关联表.txt",
    ] {
        write_file(npcres_file, b"ID\n");
    }
    write_file(
        "settings/skill/skills.txt",
        b"ID\tName\tType\tStyle1\tMaxLevel\tMaxExpandLevel\tBurstTime\tLvlSetScript\n\
          301\tLuaIntervalSkill\t1\t1\t10\t10\t2\t\\script\\skill\\test_301.lua\n",
    );
    write_file(
        "script/skill/test_301.lua",
        b"SKILL = {\n\
          \tSKILL_LEVEL_BASE_ATTRIB = {\n\
          \t\t{\"skill_cast_interval\", {{1, 15}, {10, 24}}},\n\
          \t},\n\
          }\n",
    );

    let vfs = Arc::new(VirtualFileSystem::new(&temp_root, FindFileMode::DiskFirst));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");

    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }))
    );
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::PlayerNormalSync(Box::new(
            S2cPlayerNormalSync {
                player_id: 1001,
                sex: 1,
                figure: 0,
                level: 30,
                camp: 1,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 0,
                life: 100,
                field_27: 0,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 128,
                map_y: 128,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "LocalCaster".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            },
        )))
    );
    let local_key = sim.world.local_player.expect("local player spawned");
    let remote_key = spawn_remote_npc_via_sync(&mut sim.world, &mut sim.sync, 2002);

    // 1. Pre-seed local active_cast as GameSession::request_cast does, then echo S2C 0x26 cmd=0x19:
    // Lua-resolved skill_cast_interval (15 at level 1) must be preserved/resolved, NOT clobbered to 0.
    {
        let local = sim.world.get_mut(local_key).unwrap();
        assert!(local.apply_command(NpcCommand::Attack {
            target_x: 200,
            target_y: 200,
            frames: Some(6),
        }));
        local.active_cast = Some(ActiveCastState {
            skill_id: 301,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 200, y: 200 },
            release_frame: 2,
            total_frames: 6,
            released: false,
            cooldown_delay_ticks: 15,
            cast_seq: 1,
            chain_depth: 0,
        });
    }
    sim.world
        .cooldowns
        .record_cooldown(301, sim.world.current_tick, 6, 15, 0, 0);
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 1001,
            cmd_kind: NpcCommandKind::Attack,
            param_x: 200,
            param_y: 200,
            param_z: (1 << 16) | 301,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }))
    );
    let local_cast = sim
        .world
        .get(local_key)
        .unwrap()
        .active_cast
        .expect("local active_cast after S2C 0x26");
    assert_eq!(local_cast.skill_id, 301);
    assert_eq!(local_cast.skill_level, 1);
    assert_eq!(local_cast.cooldown_delay_ticks, 15);

    // 2. Remote entity receiving S2C 0x26 cmd=0x19 for the same Lua skill gets cooldown_delay_ticks == 0.
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: 200,
            param_y: 200,
            param_z: (10 << 16) | 301,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }))
    );
    let remote_cast = sim
        .world
        .get(remote_key)
        .unwrap()
        .active_cast
        .expect("remote active_cast after S2C 0x26");
    assert_eq!(remote_cast.cooldown_delay_ticks, 0);

    // Stepping past release_frame (2) preserves entry-recorded cooldown (total_frames=6 + delay=15 - 2 ticks = 19)
    // and leaves remote cooldown unaffected.
    sim.step_ticks(2);
    assert_eq!(
        sim.world
            .cooldowns
            .remaining_ticks(301, sim.world.current_tick, &sim.world.skill_mutex),
        19
    );

    let _ = fs::remove_dir_all(&temp_root);
}

#[test]
fn attack_command_is_rejected_during_active_attack_or_cast_preserving_cur_frame() {
    let (mut world, key) = create_cast_world();
    let target = WireAttackTarget::GroundMps { x: 1024, y: 2048 };
    assert!(matches!(
        world.send_command(
            key,
            NpcCommand::Attack {
                target_x: 1024,
                target_y: 2048,
                frames: Some(6),
            },
        ),
        Ok(true)
    ));
    world.get_mut(key).expect("caster").active_cast = Some(ActiveCastState {
        skill_id: 101,
        skill_level: 1,
        target,
        release_frame: 3,
        total_frames: 6,
        released: false,
        cooldown_delay_ticks: 10,
        cast_seq: 1,
        chain_depth: 0,
    });

    world.step_single_tick(1);
    let e = world.get(key).expect("caster");
    assert_eq!(e.doing, NpcDoing::Attack);
    assert_eq!(e.cur_frame, 1);

    assert!(matches!(
        world.send_command(
            key,
            NpcCommand::Attack {
                target_x: 512,
                target_y: 512,
                frames: Some(6),
            },
        ),
        Ok(false)
    ));
    let e = world.get(key).expect("caster");
    assert_eq!(e.doing, NpcDoing::Attack);
    assert_eq!(e.cur_frame, 1);

    world.step_single_tick(2);
    world.step_single_tick(3);
    let e = world.get(key).expect("caster");
    assert_eq!(e.doing, NpcDoing::Cast);
    assert_eq!(e.cur_frame, 3);
    assert!(e.active_cast.is_some_and(|c| c.released));

    assert!(matches!(
        world.send_command(
            key,
            NpcCommand::Attack {
                target_x: 512,
                target_y: 512,
                frames: Some(6),
            },
        ),
        Ok(false)
    ));
    let e = world.get(key).expect("caster");
    assert_eq!(e.doing, NpcDoing::Cast);
    assert_eq!(e.cur_frame, 3);

    for tick in 4..=6 {
        world.step_single_tick(tick);
    }
    let e = world.get(key).expect("caster");
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.cur_frame, 0);
    assert!(matches!(
        world.send_command(
            key,
            NpcCommand::Attack {
                target_x: 512,
                target_y: 512,
                frames: Some(6),
            },
        ),
        Ok(true)
    ));
}

#[test]
fn remote_attack_command_replaces_active_attack_but_is_rejected_during_cast() {
    let (mut world, local_key) = create_cast_world();
    let mut handler = WorldSyncHandler::new();
    let remote_key = spawn_remote_npc_via_sync(&mut world, &mut handler, 2002);
    assert_ne!(world.local_player, Some(remote_key));
    assert_eq!(world.local_player, Some(local_key));

    assert!(matches!(
        world.send_command(
            remote_key,
            NpcCommand::Attack {
                target_x: 1024,
                target_y: 2048,
                frames: Some(6),
            },
        ),
        Ok(true)
    ));
    world.get_mut(remote_key).expect("remote").active_cast = Some(ActiveCastState {
        skill_id: 101,
        skill_level: 1,
        target: WireAttackTarget::GroundMps { x: 1024, y: 2048 },
        release_frame: 3,
        total_frames: 6,
        released: false,
        cooldown_delay_ticks: 0,
        cast_seq: 1,
        chain_depth: 0,
    });

    world.step_single_tick(1);
    let remote = world.get(remote_key).expect("remote");
    assert_eq!(remote.doing, NpcDoing::Attack);
    assert_eq!(remote.cur_frame, 1);

    // Remote NPCs allow authoritative Attack to replace an active Attack windup.
    assert!(matches!(
        world.send_command(
            remote_key,
            NpcCommand::Attack {
                target_x: 512,
                target_y: 512,
                frames: Some(6),
            },
        ),
        Ok(true)
    ));
    let remote = world.get(remote_key).expect("remote");
    assert_eq!(remote.doing, NpcDoing::Attack);
    assert_eq!(remote.cur_frame, 0);

    // Once in Cast (`m_Doing == 8`), Attack is rejected for remote NPCs too.
    world.get_mut(remote_key).expect("remote").active_cast = Some(ActiveCastState {
        skill_id: 101,
        skill_level: 1,
        target: WireAttackTarget::GroundMps { x: 512, y: 512 },
        release_frame: 2,
        total_frames: 6,
        released: false,
        cooldown_delay_ticks: 0,
        cast_seq: 2,
        chain_depth: 0,
    });
    world.step_single_tick(2);
    world.step_single_tick(3);
    let remote = world.get(remote_key).expect("remote");
    assert_eq!(remote.doing, NpcDoing::Cast);
    assert_eq!(remote.cur_frame, 2);

    assert!(matches!(
        world.send_command(
            remote_key,
            NpcCommand::Attack {
                target_x: 256,
                target_y: 256,
                frames: Some(6),
            },
        ),
        Ok(false)
    ));
    let remote = world.get(remote_key).expect("remote");
    assert_eq!(remote.doing, NpcDoing::Cast);
    assert_eq!(remote.cur_frame, 2);
}

#[test]
fn step_entity_tick_release_frame_preserves_entry_recorded_cooldown_deadline() {
    let (mut world, key) = create_cast_world();
    let target = WireAttackTarget::GroundMps { x: 1024, y: 2048 };
    let entry_tick: u64 = 10;
    let release_frame: u32 = 10;
    let scaled_ankylose: u32 = 8;
    let total_frames: u32 = release_frame + scaled_ankylose;

    world.current_tick = entry_tick;
    let entity = world.get_mut(key).expect("caster exists");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: 1024,
        target_y: 2048,
        frames: Some(total_frames as u16),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id: 101,
        skill_level: 1,
        target,
        release_frame,
        total_frames,
        released: false,
        cooldown_delay_ticks: 0,
        cast_seq: 1,
        chain_depth: 0,
    });
    world
        .cooldowns
        .record_cooldown(101, entry_tick, total_frames, 0, 0, 0);

    let expected_deadline = entry_tick + u64::from(total_frames);
    assert_eq!(
        world.cooldowns.action_deadline(101),
        Some(expected_deadline)
    );

    // Step across release_frame (tick 20): release event fires, but cooldown deadline
    // must remain T + release_frame + scaled_ankylose (28), not T + release_frame (20).
    for step in 1..=release_frame {
        world.step_single_tick(entry_tick + u64::from(step));
    }
    assert_eq!(world.drain_cast_release_events().len(), 1);
    assert_eq!(
        world.cooldowns.action_deadline(101),
        Some(expected_deadline)
    );
    assert_eq!(
        world.cooldowns.remaining_ticks(
            101,
            entry_tick + u64::from(release_frame),
            &world.skill_mutex
        ),
        u64::from(scaled_ankylose)
    );
}

#[test]
fn inbound_s2c_attack_zero_burst_time_defaults_to_17_frames() {
    let (mut world, _local_key) = create_cast_world();
    world.skills = SkillTable::parse(
        b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tBurstTime\n\
          483\tZeroBurstSkill\t1\t10\t10\t0\n",
    );
    assert_eq!(
        world
            .skills
            .combat_row(483)
            .expect("skill 483 row")
            .burst_time,
        0
    );

    let mut handler = WorldSyncHandler::new();
    let remote_key = spawn_remote_npc_via_sync(&mut world, &mut handler, 2002);

    // 100% speed (wire byte 10 -> action_rate = 100): burst_time == 0 must default to 17, not clamp to 1.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: 400,
            param_y: 500,
            param_z: (1 << 16) | 483,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }),
        1,
    );
    let cast_100 = world
        .get(remote_key)
        .unwrap()
        .active_cast
        .expect("active_cast for 100% speed");
    assert_eq!(cast_100.release_frame, 17);
    assert_eq!(cast_100.total_frames, 17);

    // action_rate == 0 fallback path must also default burst_time == 0 to 17.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: 400,
            param_y: 500,
            param_z: (1 << 16) | 483,
            extra: 0,
            skill_params: Some((0, 0)),
        }),
        2,
    );
    let cast_zero_rate = world
        .get(remote_key)
        .unwrap()
        .active_cast
        .expect("active_cast for action_rate == 0");
    assert_eq!(cast_zero_rate.release_frame, 17);
    assert_eq!(cast_zero_rate.total_frames, 17);

    // Unknown skill (combat_row == None) keeps the +4 ankylose fallback.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: 400,
            param_y: 500,
            param_z: (1 << 16) | 999,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }),
        3,
    );
    let cast_unknown = world
        .get(remote_key)
        .unwrap()
        .active_cast
        .expect("active_cast for unknown skill");
    assert_eq!(cast_unknown.release_frame, 17);
    assert_eq!(cast_unknown.total_frames, 21);
}

#[test]
fn rush_normal_arrival_30235_profile_stops_within_64_mps_snaps_release_and_keeps_cooldown() {
    use jx2_render::coords::WorldMpsCoord;

    let (mut world, key) = create_cast_world();
    world
        .set_entity_mps_pos(key, WorldMpsCoord::new_2d(100, 100))
        .expect("position local caster");

    let target_mps = (660, 100);
    let start_tick: u64 = 10;
    world.current_tick = start_tick;
    let entity = world.get_mut(key).expect("caster exists");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: target_mps.0,
        target_y: target_mps.1,
        frames: Some(54),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id: 30235,
        skill_level: 1,
        target: WireAttackTarget::GroundMps {
            x: target_mps.0,
            y: target_mps.1,
        },
        release_frame: 54,
        total_frames: 54,
        released: false,
        cooldown_delay_ticks: 216,
        cast_seq: 1,
        chain_depth: 0,
    });
    entity.rush = Some(RushState {
        speed_mps_per_tick: 100,
        allow_pass_target: false,
        target_mps,
    });
    world
        .cooldowns
        .record_cooldown(30235, start_tick, 0, 216, 0, 0);

    let mut release_tick = None;
    for step in 1u64..=6 {
        let tick = start_tick + step;
        world.step_single_tick(tick);
        let events = world.drain_cast_release_events();
        if !events.is_empty() {
            assert_eq!(events.len(), 1);
            release_tick = Some(tick);
            break;
        }
        let e = world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Attack);
        assert_eq!(e.cur_frame, step as u32);
        assert!(e.rush.is_some());
    }

    let arrived_tick = release_tick.expect("rush must release by tick +6, not +54");
    assert!(arrived_tick <= start_tick + 6);
    let e = world.get(key).unwrap();
    let final_pos = e.mps_pos();
    let dist = ((i64::from(final_pos.x - target_mps.0).pow(2)
        + i64::from(final_pos.y - target_mps.1).pow(2)) as f64)
        .sqrt();
    assert!(
        dist < 64.0,
        "caster must stop within <64 MPS of target, got dist={dist}"
    );
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.cur_frame, 0);
    assert_eq!(e.rush, None);
    assert_eq!(e.active_cast, None);
    assert_eq!(world.cooldowns.action_deadline(30235), Some(arrived_tick));
    assert_eq!(
        world
            .cooldowns
            .remaining_ticks(30235, arrived_tick, &world.skill_mutex),
        216
    );
}

#[test]
fn rush_barrier_block_stops_early_and_snaps_to_release() {
    use jx2_nav::ObstacleGrid;
    use jx2_render::coords::{WorldMpsCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};

    let (mut world, key) = create_cast_world();
    world
        .set_entity_mps_pos(key, WorldMpsCoord::new_2d(100, 100))
        .expect("position caster");

    let mut grid = ObstacleGrid::new();
    let mut cells = [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];
    cells[8].fill(0x11);
    grid.insert_raw_region(RegionCoord::new(0, 0), cells);
    grid.insert_raw_region(
        RegionCoord::new(1, 0),
        [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
    );
    world.set_obstacle_grid(Some(grid));

    let target_mps = (660, 100);
    let entity = world.get_mut(key).expect("caster");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: target_mps.0,
        target_y: target_mps.1,
        frames: Some(54),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id: 30235,
        skill_level: 1,
        target: WireAttackTarget::GroundMps {
            x: target_mps.0,
            y: target_mps.1,
        },
        release_frame: 10,
        total_frames: 14,
        released: false,
        cooldown_delay_ticks: 216,
        cast_seq: 1,
        chain_depth: 0,
    });
    entity.rush = Some(RushState {
        speed_mps_per_tick: 100,
        allow_pass_target: false,
        target_mps,
    });

    let mut released_at = None;
    for tick in 1u64..=5 {
        world.step_single_tick(tick);
        if !world.drain_cast_release_events().is_empty() {
            released_at = Some(tick);
            break;
        }
    }
    let tick = released_at.expect("barrier must trigger early release before tick 10");
    assert!(tick < 10);
    let e = world.get(key).unwrap();
    assert!(
        e.mps_pos().x < 256,
        "caster must stop before wall cell 8 (x=256), got x={}",
        e.mps_pos().x
    );
    assert_eq!(e.doing, NpcDoing::Cast);
    assert_eq!(e.cur_frame, 10);
    assert_eq!(e.rush, None);
}

#[test]
fn rush_allow_pass_target_continues_past_64_mps_until_release_frame() {
    use jx2_render::coords::WorldMpsCoord;

    let (mut world, key) = create_cast_world();
    world
        .set_entity_mps_pos(key, WorldMpsCoord::new_2d(100, 100))
        .expect("position caster");

    let target_mps = (250, 100);
    let entity = world.get_mut(key).expect("caster");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: target_mps.0,
        target_y: target_mps.1,
        frames: Some(5),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id: 30235,
        skill_level: 1,
        target: WireAttackTarget::GroundMps {
            x: target_mps.0,
            y: target_mps.1,
        },
        release_frame: 5,
        total_frames: 5,
        released: false,
        cooldown_delay_ticks: 0,
        cast_seq: 1,
        chain_depth: 0,
    });
    entity.rush = Some(RushState {
        speed_mps_per_tick: 100,
        allow_pass_target: true,
        target_mps,
    });

    for tick in 1u64..=4 {
        world.step_single_tick(tick);
        assert!(world.drain_cast_release_events().is_empty());
        let e = world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Attack);
        assert!(e.rush.is_some());
    }

    world.step_single_tick(5);
    assert_eq!(world.drain_cast_release_events().len(), 1);
    let e = world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.rush, None);
    assert!(
        e.mps_pos().x > target_mps.0 + 200,
        "allow_pass_target must rush well past target, got x={}",
        e.mps_pos().x
    );
}

#[test]
fn rush_immobilize_root_ends_immediately_without_moving_and_snaps_to_release() {
    use jx2_render::coords::WorldMpsCoord;

    let (mut world, key) = create_cast_world();
    world
        .set_entity_mps_pos(key, WorldMpsCoord::new_2d(100, 100))
        .expect("position caster");

    let target_mps = (660, 100);
    let entity = world.get_mut(key).expect("caster");
    entity.immobilize_root = true;
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: target_mps.0,
        target_y: target_mps.1,
        frames: Some(54),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id: 30235,
        skill_level: 1,
        target: WireAttackTarget::GroundMps {
            x: target_mps.0,
            y: target_mps.1,
        },
        release_frame: 54,
        total_frames: 58,
        released: false,
        cooldown_delay_ticks: 216,
        cast_seq: 1,
        chain_depth: 0,
    });
    entity.rush = Some(RushState {
        speed_mps_per_tick: 100,
        allow_pass_target: false,
        target_mps,
    });

    world.step_single_tick(1);
    assert_eq!(world.drain_cast_release_events().len(), 1);
    let e = world.get(key).unwrap();
    assert_eq!((e.mps_pos().x, e.mps_pos().y), (100, 100));
    assert_eq!(e.doing, NpcDoing::Cast);
    assert_eq!(e.cur_frame, 54);
    assert_eq!(e.rush, None);
}

#[test]
fn remote_type20_sync_attaches_rush_from_script_and_uses_ankylose_time() {
    use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
    use jx2_protocol::S2cSyncWorld;
    use jx2_render::coords::WorldMpsCoord;
    use jx2_vfs::{FindFileMode, VirtualFileSystem};
    use jx2_world::WorldSimulation;
    use std::fs;
    use std::sync::Arc;

    let temp_root =
        std::env::temp_dir().join(format!("jx2_cast_fsm_type20_sync_{}", std::process::id()));
    if temp_root.exists() {
        let _ = fs::remove_dir_all(&temp_root);
    }
    let write_file = |rel: &str, bytes: &[u8]| {
        let path = temp_root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&path, bytes).expect("write temp file");
    };
    write_file("settings/npcs.txt", b"Name\tKind\n");
    write_file(
        "settings/player/player_setting.ini",
        b"[Main]\nWalk=6\nRun=12\n",
    );
    write_file(
        "settings/npcres/character_name_color.ini",
        b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n",
    );
    for npcres_file in [
        "settings/npcres/人物类型.txt",
        "settings/npcres/普通npc资源.txt",
        "settings/npcres/普通npc资源信息.txt",
        "settings/npcres/基本动作表.txt",
        "settings/npcres/武器图形类型表.txt",
        "settings/npcres/无坐骑行为关联表.txt",
        "settings/npcres/有坐骑行为关联表.txt",
    ] {
        write_file(npcres_file, b"ID\n");
    }
    write_file(
        "settings/skill/skills.txt",
        b"ID\tName\tType\tStyle1\tMaxLevel\tMaxExpandLevel\tBurstTime\tBurstSpeed\tAnkyloseTime\tLvlSetScript\n\
          30235\tRush30235\t20\t2\t10\t10\t54\t-100\t0\t\\script\\skill\\test_30235.lua\n",
    );
    write_file(
        "script/skill/test_30235.lua",
        b"SKILL = {\n\
          \tSKILL_LEVEL_BASE_ATTRIB = {\n\
          \t\t{\"skill_param1\", {{1, 100}, {10, 100}}},\n\
          \t},\n\
          }\n",
    );

    let vfs = Arc::new(VirtualFileSystem::new(&temp_root, FindFileMode::DiskFirst));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }))
    );
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::PlayerNormalSync(Box::new(
            S2cPlayerNormalSync {
                player_id: 1001,
                sex: 1,
                figure: 0,
                level: 30,
                camp: 1,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 0,
                life: 100,
                field_27: 0,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 128,
                map_y: 128,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "LocalCaster".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            },
        )))
    );
    let remote_key = spawn_remote_npc_via_sync(&mut sim.world, &mut sim.sync, 2002);
    sim.world
        .set_entity_mps_pos(remote_key, WorldMpsCoord::new_2d(400, 128))
        .expect("position remote npc");

    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: 1001,
            param_z: (1 << 16) | 30235,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }))
    );

    let remote = sim.world.get(remote_key).unwrap();
    let cast = remote.active_cast.expect("remote rush active_cast");
    assert_eq!(cast.release_frame, 54);
    assert_eq!(cast.total_frames, 54);
    assert_eq!(
        remote.rush,
        Some(RushState {
            speed_mps_per_tick: 100,
            allow_pass_target: false,
            target_mps: (128, 128),
        })
    );

    sim.step_ticks(1);
    let moved_x = sim.world.get(remote_key).unwrap().mps_pos().x;
    assert!(
        moved_x < 350,
        "remote Type 20 caster must rush toward target, got x={moved_x}"
    );

    let _ = fs::remove_dir_all(&temp_root);
}

fn build_following_chain_sim(
    tag: &str,
    skills_tsv: &[u8],
    skill_res_tsv: &[u8],
    missiles_tsv: &[u8],
    missile_res_tsv: &[u8],
    script_files: &[(&str, &[u8])],
) -> (std::path::PathBuf, jx2_world::WorldSimulation, EntityKey) {
    use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
    use jx2_protocol::S2cSyncWorld;
    use jx2_vfs::{FindFileMode, VirtualFileSystem};
    use jx2_world::WorldSimulation;
    use std::fs;
    use std::sync::Arc;

    let temp_root = std::env::temp_dir().join(format!("jx2_{tag}_{}", std::process::id()));
    if temp_root.exists() {
        let _ = fs::remove_dir_all(&temp_root);
    }
    let write_file = |rel: &str, bytes: &[u8]| {
        let path = temp_root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&path, bytes).expect("write temp file");
    };
    write_file("settings/npcs.txt", b"Name\tKind\n");
    write_file(
        "settings/player/player_setting.ini",
        b"[Main]\nWalk=6\nRun=12\n",
    );
    write_file(
        "settings/npcres/character_name_color.ini",
        b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n",
    );
    for npcres_file in [
        "settings/npcres/人物类型.txt",
        "settings/npcres/普通npc资源.txt",
        "settings/npcres/普通npc资源信息.txt",
        "settings/npcres/基本动作表.txt",
        "settings/npcres/武器图形类型表.txt",
        "settings/npcres/无坐骑行为关联表.txt",
        "settings/npcres/有坐骑行为关联表.txt",
    ] {
        write_file(npcres_file, b"ID\n");
    }
    write_file("settings/skill/skills.txt", skills_tsv);
    write_file("settings/skill/skill_res.txt", skill_res_tsv);
    write_file("settings/skill/missles.txt", missiles_tsv);
    write_file("settings/skill/missle_res.txt", missile_res_tsv);
    for &(rel, bytes) in script_files {
        write_file(rel, bytes);
    }

    let vfs = Arc::new(VirtualFileSystem::new(&temp_root, FindFileMode::DiskFirst));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }))
    );
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::PlayerNormalSync(Box::new(
            S2cPlayerNormalSync {
                player_id: 1001,
                sex: 1,
                figure: 0,
                level: 30,
                camp: 1,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 0,
                life: 100,
                field_27: 0,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 100,
                map_y: 100,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "ChainTester".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            },
        )))
    );
    let key = sim.world.local_player.expect("local player exists");
    (temp_root, sim, key)
}

#[test]
fn following_skill_30235_chains_to_993_with_vfx_missiles_and_preserved_dir() {
    let skills_tsv = concat!(
        "ID\tName\tType\tStyle1\tMaxLevel\tMaxExpandLevel\tBurstTime\tBurstSpeed\tAnkyloseTime\t",
        "MissleID\tMissleWaitTime\tMissleNum\tMisslesForm\tMissleReferenceFrame\tMissleGenerateOrder\tMissleGenerateData\t",
        "FollowingSkillID\tFollowingSkillBurstMode\tFollowingSkillTargetType\tLvlSetScript\n",
        "30235\tRush30235\t20\t2\t10\t10\t54\t-100\t0\t0\t0\t0\t0\t0\t0\t0\t993\t0\t0\t\\script\\skill\\test_30235.lua\n",
        "993\tFollow993\t1\t2\t10\t10\t18\t200\t0\t105\t6\t5\t4\t1\t2\t2\t0\t0\t0\t\n",
    );
    let skill_res_tsv = concat!(
        "ID\tName\tLauncherBurstSFX_1\tLauncherBurstSFXPos_1\tLauncherBurstSFXWaittime_1\n",
        "30235\tRush30235\t\t0\t0\n",
        "993\tFollow993\t秘籍\\mj007_a(混沌五岳拳).3e\t1\t0\n",
    );
    let missiles_tsv = concat!(
        "ID\tName\tType\tMoveKind\tSpeed\tLifeTime\tCollidRangeW\tCollidRangeH\tAutoExplode\n",
        "105\tZhenYue\t0\t1\t16\t2\t5\t5\t0\n",
    );
    let missile_res_tsv = "ID\tName\n105\tZhenYue\n";
    let script_30235 = b"SKILL = {\n\
        \tSKILL_LEVEL_BASE_ATTRIB = {\n\
        \t\t{\"skill_param1\", {{1, 100}, {10, 100}}},\n\
        \t},\n\
        }\n";

    let (temp_root, mut sim, key) = build_following_chain_sim(
        "follow_30235_993",
        skills_tsv.as_bytes(),
        skill_res_tsv.as_bytes(),
        missiles_tsv.as_bytes(),
        missile_res_tsv.as_bytes(),
        &[("script/skill/test_30235.lua", script_30235)],
    );

    let target_mps = (660, 100);
    let expected_dir = {
        let entity = sim.world.get_mut(key).expect("caster");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: target_mps.0,
            target_y: target_mps.1,
            frames: Some(54),
        }));
        let cast_seq = entity.allocate_cast_seq();
        entity.last_skill_id = 30235;
        entity.last_skill_level = 1;
        entity.last_attack_target = Some(WireAttackTarget::GroundMps {
            x: target_mps.0,
            y: target_mps.1,
        });
        entity.burst_speed_rate = 100;
        entity.active_cast = Some(ActiveCastState {
            skill_id: 30235,
            skill_level: 1,
            target: WireAttackTarget::GroundMps {
                x: target_mps.0,
                y: target_mps.1,
            },
            release_frame: 54,
            total_frames: 54,
            released: false,
            cooldown_delay_ticks: 216,
            cast_seq,
            chain_depth: 0,
        });
        entity.rush = Some(RushState {
            speed_mps_per_tick: 100,
            allow_pass_target: false,
            target_mps,
        });
        entity.dir
    };

    let mut chained_at = None;
    for step in 1u64..=6 {
        sim.step_ticks(1);
        let events = sim.world.drain_cast_release_events();
        if !events.is_empty() {
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].skill_id, 30235);
            chained_at = Some(step);
            break;
        }
    }
    assert!(
        chained_at.is_some(),
        "30235 must arrive and chain within 6 ticks"
    );

    let e = sim.world.get(key).unwrap();
    let caster_mps = e.mps_pos();
    let dist = ((i64::from(caster_mps.x - target_mps.0).pow(2)
        + i64::from(caster_mps.y - target_mps.1).pow(2)) as f64)
        .sqrt();
    assert!(dist < 64.0, "expected rush to stop < 64 MPS, got {dist}");
    assert_eq!(e.doing, NpcDoing::Attack);
    assert_eq!(e.cur_frame, 0);
    assert_eq!(e.total_frames, 9);
    assert_eq!(e.last_skill_id, 993);
    assert_eq!(e.burst_speed_rate, 200);
    assert_eq!(e.dir, expected_dir);
    assert_eq!(e.rush, None);
    let cast = e.active_cast.expect("993 active_cast");
    assert_eq!(cast.skill_id, 993);
    assert_eq!(cast.chain_depth, 1);
    assert_eq!(cast.release_frame, 9);
    assert_eq!(cast.total_frames, 9);
    assert_eq!(
        cast.target,
        WireAttackTarget::GroundMps {
            x: caster_mps.x,
            y: caster_mps.y,
        }
    );

    let vfx_matches: Vec<_> = sim
        .world
        .skill_effects()
        .iter()
        .filter(|fx| {
            jx2_data::encoding::decode_text(&fx.raw_sfx_path) == "秘籍\\mj007_a(混沌五岳拳).3e"
        })
        .collect();
    assert_eq!(
        vfx_matches.len(),
        1,
        "993 LauncherBurstSFX_1 must spawn once"
    );
    assert_eq!(
        sim.world.missiles.len(),
        5,
        "993 must spawn 5 MissleID=105 missiles"
    );
    let mut wait_ticks: Vec<i32> = Vec::new();
    for (_, m) in sim.world.missiles.iter() {
        assert_eq!(m.def_id, 105);
        assert_eq!(m.skill_id, 993);
        wait_ticks.push(m.wait_ticks);
    }
    // Base MissleWaitTime=6 scaled by 200% -> 3 (stored as 3 - 1 = 2); MissleGenerateOrder=2 staggers subsequent missiles.
    assert_eq!(wait_ticks.iter().copied().min(), Some(2));

    // Step through ticks 1..=8 of 993: no duplicate VFX or missile spawns; missiles enter Fly at tick 1.
    for tick in 1..=8 {
        sim.step_ticks(1);
        assert!(sim.world.drain_cast_release_events().is_empty());
        let e = sim.world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Attack);
        assert_eq!(e.cur_frame, tick);
        let vfx_count = sim
            .world
            .skill_effects()
            .iter()
            .filter(|fx| {
                jx2_data::encoding::decode_text(&fx.raw_sfx_path) == "秘籍\\mj007_a(混沌五岳拳).3e"
            })
            .count();
        assert_eq!(
            vfx_count, 1,
            "993 VFX must not duplicate during Attack ticks"
        );
    }

    // Tick 9 completes 993 and returns to Stand.
    sim.step_ticks(1);
    let release_993 = sim.world.drain_cast_release_events();
    assert_eq!(release_993.len(), 1);
    assert_eq!(release_993[0].skill_id, 993);
    let e = sim.world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.active_cast, None);
    assert_eq!(e.cur_frame, 0);

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[test]
fn following_skill_blocked_when_burst_mode_is_two() {
    let skills_tsv = concat!(
        "ID\tName\tType\tStyle1\tMaxLevel\tMaxExpandLevel\tBurstTime\tBurstSpeed\tAnkyloseTime\t",
        "FollowingSkillID\tFollowingSkillBurstMode\tFollowingSkillTargetType\n",
        "401\tBlockedParent\t1\t1\t10\t10\t2\t100\t0\t402\t2\t0\n",
        "402\tNeverChained\t1\t1\t10\t10\t5\t100\t0\t0\t0\t0\n",
    );
    let (temp_root, mut sim, key) = build_following_chain_sim(
        "follow_mode_2",
        skills_tsv.as_bytes(),
        b"ID\tName\n",
        b"ID\tName\n",
        b"ID\tName\n",
        &[],
    );

    {
        let entity = sim.world.get_mut(key).expect("caster");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 160,
            target_y: 100,
            frames: Some(2),
        }));
        let cast_seq = entity.allocate_cast_seq();
        entity.last_skill_id = 401;
        entity.active_cast = Some(ActiveCastState {
            skill_id: 401,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 160, y: 100 },
            release_frame: 2,
            total_frames: 2,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq,
            chain_depth: 0,
        });
    }

    sim.step_ticks(2);
    let e = sim.world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.active_cast, None);
    assert_eq!(e.last_skill_id, 401);

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[test]
fn following_skill_cycle_guard_stops_at_max_chain_depth() {
    let skills_tsv = concat!(
        "ID\tName\tType\tStyle1\tMaxLevel\tMaxExpandLevel\tBurstTime\tBurstSpeed\tAnkyloseTime\t",
        "FollowingSkillID\tFollowingSkillBurstMode\tFollowingSkillTargetType\n",
        "501\tCycleA\t1\t1\t10\t10\t1\t100\t1\t502\t0\t0\n",
        "502\tCycleB\t1\t1\t10\t10\t1\t100\t0\t501\t1\t0\n",
    );
    let (temp_root, mut sim, key) = build_following_chain_sim(
        "follow_cycle_guard",
        skills_tsv.as_bytes(),
        b"ID\tName\n",
        b"ID\tName\n",
        b"ID\tName\n",
        &[],
    );

    {
        let entity = sim.world.get_mut(key).expect("caster");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 160,
            target_y: 100,
            frames: Some(2),
        }));
        let cast_seq = entity.allocate_cast_seq();
        entity.last_skill_id = 501;
        entity.active_cast = Some(ActiveCastState {
            skill_id: 501,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 160, y: 100 },
            release_frame: 1,
            total_frames: 2,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq,
            chain_depth: 0,
        });
    }

    // 501 (2 ticks, depth 0) -> 502 (1 tick, depth 1) -> 501 (2 ticks, depth 2)
    // -> 502 (1 tick, depth 3) -> 501 (2 ticks, depth 4) -> Stand. Total = 8 ticks.
    for (expected_skill, expected_depth, ticks) in [
        (501, 0u8, 2),
        (502, 1, 1),
        (501, 2, 2),
        (502, 3, 1),
        (501, 4, 2),
    ] {
        let e = sim.world.get(key).unwrap();
        let cast = e.active_cast.expect("active cast during chain");
        assert_eq!(cast.skill_id, expected_skill);
        assert_eq!(cast.chain_depth, expected_depth);
        sim.step_ticks(ticks);
    }

    let e = sim.world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.active_cast, None);

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[test]
fn following_skill_nonzero_target_type_preserves_target_and_updates_dir() {
    let skills_tsv = concat!(
        "ID\tName\tType\tStyle1\tMaxLevel\tMaxExpandLevel\tBurstTime\tBurstSpeed\tAnkyloseTime\t",
        "FollowingSkillID\tFollowingSkillBurstMode\tFollowingSkillTargetType\n",
        "601\tParent\t1\t1\t10\t10\t1\t100\t0\t602\t0\t1\n",
        "602\tFollowTarget\t1\t1\t10\t10\t2\t100\t0\t0\t0\t0\n",
    );
    let (temp_root, mut sim, key) = build_following_chain_sim(
        "follow_nonzero_target",
        skills_tsv.as_bytes(),
        b"ID\tName\n",
        b"ID\tName\n",
        b"ID\tName\n",
        &[],
    );

    let target = WireAttackTarget::GroundMps { x: 100, y: 260 };
    let expected_dir = jx2_world::dir64_from_delta(0, 160);
    {
        let entity = sim.world.get_mut(key).expect("caster");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 200,
            target_y: 100,
            frames: Some(1),
        }));
        let cast_seq = entity.allocate_cast_seq();
        entity.active_cast = Some(ActiveCastState {
            skill_id: 601,
            skill_level: 1,
            target,
            release_frame: 1,
            total_frames: 1,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq,
            chain_depth: 0,
        });
    }

    sim.step_ticks(1);
    let e = sim.world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Attack);
    assert_eq!(e.dir, expected_dir);
    let cast = e.active_cast.expect("chained cast");
    assert_eq!(cast.skill_id, 602);
    assert_eq!(cast.target, target);

    let _ = std::fs::remove_dir_all(&temp_root);
}
