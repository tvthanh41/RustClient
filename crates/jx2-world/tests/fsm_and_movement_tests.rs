use jx2_render::LogicalAction;
use jx2_world::{
    can_change_doing, dir64_cos_q10, dir64_from_delta, dir64_sin_q10, move_one_step,
    EntityEquipment, FiveElementSeries, MapCellCoord, NpcCommand, NpcDoing, NpcKind,
    NpcTemplateTable, RegionCoord, WorldEntity, WorldMpsCoord, WorldState, DIR64_COS_Q10,
    DIR64_SIN_Q10,
};

fn create_test_world() -> WorldState {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    let mut world = WorldState::new(table);
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    world
}

fn create_test_entity(
    dw_id: u32,
    spatial: MapCellCoord,
    walk_speed: u16,
    run_speed: u16,
) -> WorldEntity {
    WorldEntity {
        key: slotmap::KeyData::default().into(),
        dw_id,
        template_id: 1,
        level: 1,
        kind: NpcKind::Player,
        series: FiveElementSeries::Metal,
        camp: 0,
        current_camp: 0,
        name: "TestHero".into(),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        stall_name: String::new(),
        npc_res_type: "TestRes".into(),
        walk_speed,
        run_speed,
        jump_speed: 20,
        life_percent: 100,
        equipment: EntityEquipment::default(),
        dir: 0,
        map_z: 0,
        stature_offset: 0,
        doing: NpcDoing::Stand,
        cur_frame: 0,
        total_frames: 0,
        target_mps: None,
        spatial,
        region_slot: None,
        last_active_tick: None,
    }
}

#[test]
fn dir64_trig_and_heading_match_isometric_compass_axes() {
    // Check 64-entry size
    assert_eq!(DIR64_COS_Q10.len(), 64);
    assert_eq!(DIR64_SIN_Q10.len(), 64);

    // Cardinal Axes (clockwise from Due South)
    // 0 = Due South (dx = 0, dy = +1024)
    assert_eq!(dir64_cos_q10(0), 0);
    assert_eq!(dir64_sin_q10(0), 1024);
    assert_eq!(dir64_from_delta(0, 100), 0);

    // 16 = Due West (dx = -1024, dy = 0)
    assert_eq!(dir64_cos_q10(16), -1024);
    assert_eq!(dir64_sin_q10(16), 0);
    assert_eq!(dir64_from_delta(-100, 0), 16);

    // 32 = Due North (dx = 0, dy = -1024)
    assert_eq!(dir64_cos_q10(32), 0);
    assert_eq!(dir64_sin_q10(32), -1024);
    assert_eq!(dir64_from_delta(0, -100), 32);

    // 48 = Due East (dx = +1024, dy = 0)
    assert_eq!(dir64_cos_q10(48), 1024);
    assert_eq!(dir64_sin_q10(48), 0);
    assert_eq!(dir64_from_delta(100, 0), 48);

    // Diagonal Intercardinal Headings
    // 8 = South-West (dx = -724, dy = +724)
    assert_eq!(dir64_cos_q10(8), -724);
    assert_eq!(dir64_sin_q10(8), 724);
    assert_eq!(dir64_from_delta(-100, 100), 8);

    // 24 = North-West (dx = -724, dy = -724)
    assert_eq!(dir64_cos_q10(24), -724);
    assert_eq!(dir64_sin_q10(24), -724);
    assert_eq!(dir64_from_delta(-100, -100), 24);

    // 40 = North-East (dx = +724, dy = -724)
    assert_eq!(dir64_cos_q10(40), 724);
    assert_eq!(dir64_sin_q10(40), -724);
    assert_eq!(dir64_from_delta(100, -100), 40);

    // 56 = South-East (dx = +724, dy = +724)
    assert_eq!(dir64_cos_q10(56), 724);
    assert_eq!(dir64_sin_q10(56), 724);
    assert_eq!(dir64_from_delta(100, 100), 56);

    // Zero delta
    assert_eq!(dir64_from_delta(0, 0), 0);
}

#[test]
fn walk_and_run_commands_step_subcell_and_transition_to_stand_on_arrival() {
    let mut world = create_test_world();

    // Spawn entity at origin of region (0, 0), which is MPS (0, 0)
    let init_spatial = MapCellCoord::new(RegionCoord::new(0, 0), 0, 0);
    let entity = create_test_entity(1001, init_spatial, 10, 20);
    let key = world.spawn_entity(entity).expect("spawn succeeds");

    assert_eq!(
        world.get(key).unwrap().mps_pos(),
        WorldMpsCoord::new(0, 0, 0)
    );
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);

    // Issue Walk command towards (600, 0).
    // Region width is 512 MPS, so target (600, 0) is inside Region (1, 0) at cell_x = 2!
    let accepted = world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 600,
                target_mps_y: 0,
            },
        )
        .expect("send_command succeeds");
    assert!(accepted);

    let ent = world.get(key).unwrap();
    assert_eq!(ent.doing, NpcDoing::Walk);
    assert_eq!(ent.target_mps, Some((600, 0)));
    assert_eq!(ent.dir, 48); // Due East

    // Step 50 ticks (at 10 MPS/tick -> 500 MPS)
    for _ in 0..50 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
    }

    let ent50 = world.get(key).unwrap();
    assert_eq!(ent50.doing, NpcDoing::Walk);
    assert_eq!(ent50.spatial.region, RegionCoord::new(0, 0));
    assert_eq!(ent50.mps_pos().x, 500);

    // Step 2 more ticks (at 10 MPS/tick):
    // Tick 51: 510 MPS (Region 0, cell 15)
    world.step_entity_fsm(key).expect("fsm step succeeds");
    assert_eq!(world.get(key).unwrap().mps_pos().x, 510);
    assert_eq!(
        world.get(key).unwrap().spatial.region,
        RegionCoord::new(0, 0)
    );

    // Tick 52: crosses region boundary at 512 into Region (1, 0)!
    world.step_entity_fsm(key).expect("fsm step succeeds");
    let ent52 = world.get(key).unwrap();
    assert_eq!(ent52.mps_pos().x, 520);
    assert_eq!(ent52.spatial.region, RegionCoord::new(1, 0));
    assert_eq!(ent52.spatial.cell_x, 0); // 520 - 512 = 8 MPS into cell 0
    assert!(ent52.region_slot.is_some());

    // Step remaining 8 ticks to arrive at 600 MPS
    for _ in 0..8 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
    }

    // Arrival assertion: destination reached!
    let final_ent = world.get(key).unwrap();
    assert_eq!(final_ent.mps_pos().x, 600);
    assert_eq!(final_ent.doing, NpcDoing::Stand);
    assert_eq!(final_ent.target_mps, None);
    assert_eq!(final_ent.cur_frame, 0);

    // Now issue Run command from (600, 0) back to (100, 0) at speed 20 MPS/tick
    let accepted_run = world
        .send_command(
            key,
            NpcCommand::Run {
                target_mps_x: 100,
                target_mps_y: 0,
            },
        )
        .expect("send_command succeeds");
    assert!(accepted_run);

    let ent_run = world.get(key).unwrap();
    assert_eq!(ent_run.doing, NpcDoing::Run);
    assert_eq!(ent_run.dir, 16); // Due West

    // 600 -> 100 = 500 MPS. At 20 MPS/tick -> 25 ticks.
    for _ in 0..25 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
    }

    let arrived_run = world.get(key).unwrap();
    assert_eq!(arrived_run.mps_pos().x, 100);
    assert_eq!(arrived_run.doing, NpcDoing::Stand);
    assert_eq!(arrived_run.target_mps, None);
    assert_eq!(arrived_run.spatial.region, RegionCoord::new(0, 0));
}

#[test]
fn fsm_priority_guard_blocks_walk_during_hurt_and_death() {
    let mut world = create_test_world();
    let init_spatial = MapCellCoord::new(RegionCoord::new(0, 0), 2, 2);
    let entity = create_test_entity(2001, init_spatial, 10, 20);
    let key = world.spawn_entity(entity).expect("spawn succeeds");

    // Initial state: Stand
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);

    // Direct guard verification
    assert!(can_change_doing(
        NpcDoing::Stand,
        0,
        0,
        &NpcCommand::Hurt { frames: 4 }
    ));
    assert!(!can_change_doing(
        NpcDoing::Hurt,
        0,
        4,
        &NpcCommand::Walk {
            target_mps_x: 200,
            target_mps_y: 200,
        }
    ));

    // 1. Send Hurt command with 4 frames duration
    let hurt_accepted = world
        .send_command(key, NpcCommand::Hurt { frames: 4 })
        .expect("send_command succeeds");
    assert!(hurt_accepted);

    let ent = world.get(key).unwrap();
    assert_eq!(ent.doing, NpcDoing::Hurt);
    assert_eq!(ent.cur_frame, 0);
    assert_eq!(ent.total_frames, 4);

    // 2. Attempt Walk during Hurt: priority guard MUST block it!
    let walk_during_hurt = world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 200,
                target_mps_y: 200,
            },
        )
        .expect("send_command succeeds");
    assert!(!walk_during_hurt);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Hurt);
    assert_eq!(world.get(key).unwrap().target_mps, None);

    // Tick 1..3: still actively staggering, Walk remains blocked
    for frame in 1..=3 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
        assert_eq!(world.get(key).unwrap().cur_frame, frame);
        let blocked = world
            .send_command(
                key,
                NpcCommand::Walk {
                    target_mps_x: 200,
                    target_mps_y: 200,
                },
            )
            .expect("send_command succeeds");
        assert!(!blocked);
    }

    // Tick 4: reaches total_frames (4) -> automatically recovers to Stand!
    world.step_entity_fsm(key).expect("fsm step succeeds");
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);

    // Now Walk is accepted!
    let walk_after_hurt = world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 200,
                target_mps_y: 200,
            },
        )
        .expect("send_command succeeds");
    assert!(walk_after_hurt);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Walk);

    // 3. Send Death: Death overrides Walk
    let death_accepted = world
        .send_command(key, NpcCommand::Death)
        .expect("send_command succeeds");
    assert!(death_accepted);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Death);

    // Death blocks Walk, Run, Attack, Hurt
    assert!(!world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 100,
                target_mps_y: 100
            }
        )
        .unwrap());
    assert!(!world
        .send_command(
            key,
            NpcCommand::Run {
                target_mps_x: 100,
                target_mps_y: 100
            }
        )
        .unwrap());
    assert!(!world
        .send_command(
            key,
            NpcCommand::Attack {
                target_x: 100,
                target_y: 100
            }
        )
        .unwrap());
    assert!(!world
        .send_command(key, NpcCommand::Hurt { frames: 5 })
        .unwrap());

    // FSM ticks keep entity dead
    world.step_entity_fsm(key).expect("fsm step succeeds");
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Death);

    // Revive is the only command accepted in Death state
    let revive_accepted = world
        .send_command(key, NpcCommand::Revive)
        .expect("send_command succeeds");
    assert!(revive_accepted);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Revive);
}

#[test]
fn doing_to_logical_action_maps_all_states_to_npcres_logical_action() {
    // Exhaustively maps all 29 states (0..=28)
    assert_eq!(
        NpcDoing::None.to_logical_action(),
        LogicalAction::NormalStand
    );
    assert_eq!(
        NpcDoing::Stand.to_logical_action(),
        LogicalAction::NormalStand
    );
    assert_eq!(NpcDoing::Walk.to_logical_action(), LogicalAction::Walk);
    assert_eq!(NpcDoing::Run.to_logical_action(), LogicalAction::Run);
    assert_eq!(NpcDoing::Jump.to_logical_action(), LogicalAction::Run);
    assert_eq!(NpcDoing::Skill.to_logical_action(), LogicalAction::Attack1);
    assert_eq!(NpcDoing::Magic.to_logical_action(), LogicalAction::Attack1);
    assert_eq!(NpcDoing::Attack.to_logical_action(), LogicalAction::Attack1);
    assert_eq!(
        NpcDoing::Sit.to_logical_action(),
        LogicalAction::NormalStand
    );
    assert_eq!(NpcDoing::Hurt.to_logical_action(), LogicalAction::Hurt);
    assert_eq!(NpcDoing::Death.to_logical_action(), LogicalAction::Death);
    assert_eq!(NpcDoing::Defense.to_logical_action(), LogicalAction::Block);
    assert_eq!(
        NpcDoing::Idle.to_logical_action(),
        LogicalAction::NormalStand
    );
    assert_eq!(
        NpcDoing::SpecialSkill.to_logical_action(),
        LogicalAction::Attack1
    );
    assert_eq!(
        NpcDoing::Special1.to_logical_action(),
        LogicalAction::CritAttack
    );
    assert_eq!(
        NpcDoing::Special2.to_logical_action(),
        LogicalAction::CritAttack
    );
    assert_eq!(
        NpcDoing::Special3.to_logical_action(),
        LogicalAction::CritAttack
    );
    assert_eq!(
        NpcDoing::RunAttack.to_logical_action(),
        LogicalAction::Attack1
    );
    assert_eq!(
        NpcDoing::ManyAttack.to_logical_action(),
        LogicalAction::Attack2
    );
    assert_eq!(
        NpcDoing::JumpAttack.to_logical_action(),
        LogicalAction::CritAttack
    );
    assert_eq!(NpcDoing::Revive.to_logical_action(), LogicalAction::GetUp);
    assert_eq!(
        NpcDoing::Stall.to_logical_action(),
        LogicalAction::NormalStand
    );
    assert_eq!(NpcDoing::MovePos.to_logical_action(), LogicalAction::Run);
    assert_eq!(
        NpcDoing::KnockBack.to_logical_action(),
        LogicalAction::Knockback
    );
    assert_eq!(NpcDoing::Drag.to_logical_action(), LogicalAction::Knockback);
    assert_eq!(
        NpcDoing::Special4.to_logical_action(),
        LogicalAction::CritAttack
    );
    assert_eq!(
        NpcDoing::None2.to_logical_action(),
        LogicalAction::NormalStand
    );
    assert_eq!(
        NpcDoing::RunAttackMagic.to_logical_action(),
        LogicalAction::Attack1
    );
    assert_eq!(
        NpcDoing::Pet.to_logical_action(),
        LogicalAction::NormalStand
    );
}

#[test]
fn zero_delta_and_zero_speed_safely_transition_to_stand() {
    let mut world = create_test_world();
    let init_spatial = MapCellCoord::new(RegionCoord::new(0, 0), 4, 4);
    let entity = create_test_entity(3001, init_spatial, 10, 20);
    let key = world.spawn_entity(entity).expect("spawn succeeds");

    let cur_mps = world.get(key).unwrap().mps_pos();

    // 1. Walk command with same coordinate (zero delta)
    let accepted = world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: cur_mps.x,
                target_mps_y: cur_mps.y,
            },
        )
        .expect("send_command succeeds");
    assert!(accepted);
    // Immediately remains Stand, never hangs
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(key).unwrap().target_mps, None);

    // 2. Zero speed entity movement step
    let step_result = move_one_step(&init_spatial, cur_mps.x + 50, cur_mps.y + 50, 0);
    assert!(step_result.reached);
    assert_eq!(step_result.next_spatial, init_spatial);
}

#[test]
fn skill_casting_poise_blocks_hurt_until_complete() {
    let mut world = create_test_world();
    let init_spatial = MapCellCoord::new(RegionCoord::new(0, 0), 1, 1);
    let entity = create_test_entity(4001, init_spatial, 10, 20);
    let key = world.spawn_entity(entity).expect("spawn succeeds");

    // Cast skill
    world
        .send_command(
            key,
            NpcCommand::Skill {
                skill_id: 10,
                skill_level: 1,
                target_x: 100,
                target_y: 100,
            },
        )
        .expect("send_command succeeds");

    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Skill);

    // Poise guard: incoming Hurt is blocked while skill casting is active (VA 0x0049ee48..0x0049ee5b)
    let hurt_during_cast = world
        .send_command(key, NpcCommand::Hurt { frames: 5 })
        .expect("send_command succeeds");
    assert!(!hurt_during_cast);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Skill);

    // Step 18 ticks until skill casting completes
    for _ in 0..18 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
    }

    // Now returned to Stand
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);
}
