use jx2_protocol::npc::{
    NpcCommandKind, PackedNpcPosition, S2cNpcCommandSync, S2cNpcDeathSync, S2cNpcNormalSync,
};
use jx2_protocol::{ServerPacket, WireAttackTarget};
use jx2_world::{
    ActiveCastState, CastReleaseEvent, EntityEquipment, EntityKey, FiveElementSeries, MapCellCoord,
    NpcCommand, NpcDoing, NpcKind, NpcTemplateTable, PlayerNormalSyncMirror, RegionCoord,
    WorldEntity, WorldState, WorldSyncHandler,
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
        current_camp: 1,
        name: "Caster".into(),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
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

    // Tick 3: release_frame reached -> Attack -> Cast, emit 1 CastReleaseEvent, record cooldown.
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
    assert_eq!(world.cooldowns.action_deadline(101), Some(6));
    assert_eq!(
        world.cooldowns.remaining_ticks(101, 3, &world.skill_mutex),
        13
    );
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
    });

    world.step_single_tick(1);
    let e = world.get(key).unwrap();
    assert_eq!(e.doing, NpcDoing::Stand);
    assert_eq!(e.active_cast, None);
    assert!(world.drain_cast_release_events().is_empty());
}
