use jx2_render::LogicalAction;
use jx2_world::{
    can_change_doing, dir64_cos_q10, dir64_from_delta, dir64_sin_q10, move_one_step,
    EntityEquipment, FiveElementSeries, MapCellCoord, NpcCommand, NpcDoing, NpcKind,
    NpcTemplateTable, PlayerNormalSyncMirror, RegionCoord, WorldEntity, WorldMpsCoord, WorldState,
    DEFAULT_UNLINKED_ACTION_FRAMES, DIR64_COS_Q10, DIR64_SIN_Q10, MAX_STEP_SPEED_MPS,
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
        sex: 0,
        figure: 0,
        kind: NpcKind::Player,
        series: FiveElementSeries::Metal,
        camp: 0,
        route: 0,
        current_camp: 0,
        name: "TestHero".into(),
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
        run_speed,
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

    // Bit-exact test vectors from binary g_GetDirIndex (VA 0x004afbc0)
    // Proves exact sine-table projection over linear octant interpolation:
    assert_eq!(dir64_from_delta(-100, 50), 11);
    assert_eq!(dir64_from_delta(100, 50), 53);
    assert_eq!(dir64_from_delta(50, 100), 59);
    assert_eq!(dir64_from_delta(-50, 100), 5);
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
        false,
        &NpcCommand::Hurt { frames: 4 }
    ));
    assert!(!can_change_doing(
        NpcDoing::Hurt,
        0,
        4,
        false,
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

    // 3. Send Death (`cmd 8` -> m_Doing == 5): Death overrides Walk
    let death_accepted = world
        .send_command(key, NpcCommand::Death { frames: None })
        .expect("send_command succeeds");
    assert!(death_accepted);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Death);

    // Death blocks Walk, Run, Attack, Hurt, Knockdown, and repeated Death
    // (`CanChangeDoing` VA 0x0049ee3f..0x0049ee4c accepts ONLY `cmd 9` Corpse).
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
                target_y: 100,
                frames: None,
            }
        )
        .unwrap());
    assert!(!world
        .send_command(key, NpcCommand::Hurt { frames: 5 })
        .unwrap());
    assert!(!world
        .send_command(key, NpcCommand::Knockdown { frames: None })
        .unwrap());
    assert!(!world
        .send_command(key, NpcCommand::Death { frames: None })
        .unwrap());

    // FSM ticks keep entity in Death (0x004a6c62 skips OnStand for m_Doing == 5), even past total_frames.
    for _ in 0..25 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
    }
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Death);

    // Corpse (`cmd 9`) is the only external command accepted in Death state.
    let corpse_accepted = world
        .send_command(key, NpcCommand::Corpse { frames: Some(0) })
        .expect("send_command succeeds");
    assert!(corpse_accepted);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Corpse);

    // Corpse (`m_Doing == 6`) rejects ALL commands and holds across FSM ticks (`VA 0x0049ee4e..0x0049ee5d`).
    assert!(!world
        .send_command(key, NpcCommand::Revive { frames: None })
        .unwrap());
    assert!(!world
        .send_command(key, NpcCommand::Hurt { frames: 5 })
        .unwrap());
    world.step_entity_fsm(key).expect("fsm step succeeds");
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Corpse);
}

#[test]
fn doing_to_logical_action_maps_all_states_to_npcres_logical_action() {
    // Grounded in KNpc::Paint jump table at VA 0x004a2574 and 基本动作表.txt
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
    assert_eq!(NpcDoing::Death.to_logical_action(), LogicalAction::Death);
    assert_eq!(NpcDoing::Corpse.to_logical_action(), LogicalAction::Death);
    assert_eq!(NpcDoing::Attack.to_logical_action(), LogicalAction::Attack1);
    // Cast (8) shares 0x004a1827 with Attack (7) at VA 0x004a2574
    assert_eq!(NpcDoing::Cast.to_logical_action(), LogicalAction::Attack1);
    assert_eq!(NpcDoing::Hurt.to_logical_action(), LogicalAction::Hurt);
    assert_eq!(
        NpcDoing::Knockdown.to_logical_action(),
        LogicalAction::Knockdown
    );
    assert_eq!(NpcDoing::GetUp.to_logical_action(), LogicalAction::GetUp);
    assert_eq!(NpcDoing::Hurt2.to_logical_action(), LogicalAction::Hurt);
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
    // MovePos shares 0x004a1567 with Revive at VA 0x004a2574!
    assert_eq!(NpcDoing::MovePos.to_logical_action(), LogicalAction::GetUp);
    assert_eq!(
        NpcDoing::KnockBack.to_logical_action(),
        LogicalAction::Knockback
    );
    assert_eq!(NpcDoing::Drag.to_logical_action(), LogicalAction::Knockback);
    assert_eq!(
        NpcDoing::Special4.to_logical_action(),
        LogicalAction::CritAttack
    );
    // None2 shares 0x004a21c0 with ManyAttack at VA 0x004a2574!
    assert_eq!(NpcDoing::None2.to_logical_action(), LogicalAction::Attack2);
    assert_eq!(
        NpcDoing::RunAttackMagic.to_logical_action(),
        LogicalAction::Attack1
    );
    assert_eq!(
        NpcDoing::Pet.to_logical_action(),
        LogicalAction::NormalStand
    );
    assert_eq!(NpcDoing::Block.to_logical_action(), LogicalAction::Block);
    assert_eq!(NpcDoing::Dodge.to_logical_action(), LogicalAction::Dodge);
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
fn cast_interrupted_by_hurt_and_knockdown_recovers_via_getup() {
    let mut world = create_test_world();
    let init_spatial = MapCellCoord::new(RegionCoord::new(0, 0), 1, 1);
    let entity = create_test_entity(4001, init_spatial, 10, 20);
    let key = world.spawn_entity(entity).expect("spawn succeeds");

    // 1. Test Cast (m_Doing == 8, entered via KSkill::Cast 0x004a3e50):
    // Interruptible by Hurt (cmd 10), Knockdown (cmd 11), Death (cmd 8), Corpse (cmd 9).
    world
        .send_command(
            key,
            NpcCommand::Cast {
                skill_id: 10,
                skill_level: 1,
                target_x: 100,
                target_y: 100,
                frames: Some(10),
            },
        )
        .expect("send_command succeeds");

    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Cast);

    // Incoming Hurt interrupts Cast!
    let hurt_accepted = world
        .send_command(key, NpcCommand::Hurt { frames: 3 })
        .expect("send_command succeeds");
    assert!(hurt_accepted);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Hurt);

    // Step 3 ticks to recover from Hurt
    for _ in 0..3 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
    }
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);

    // 2. Test Knockdown (m_Doing == 10, cmd 11) -> GetUp (m_Doing == 11, 27 frames) -> Stand:
    world
        .send_command(key, NpcCommand::Knockdown { frames: Some(6) })
        .expect("send_command succeeds");
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Knockdown);

    // While Knockdown is active, voluntary Walk is blocked.
    assert!(!world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 200,
                target_mps_y: 200,
            },
        )
        .unwrap());

    // Step 6 ticks: Knockdown transitions into GetUp (0x1b = 27 frames), NOT Death/Stand.
    for _ in 0..6 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
    }
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::GetUp);
    assert_eq!(world.get(key).unwrap().total_frames, 0x1b);

    // Step 27 ticks until GetUp finishes back to Stand.
    for _ in 0..0x1b {
        world.step_entity_fsm(key).expect("fsm step succeeds");
    }
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);
}

#[test]
fn knockback_forced_movement_and_speed_clamp() {
    let mut world = create_test_world();
    let init_spatial = MapCellCoord::new(RegionCoord::new(0, 0), 0, 0);
    let entity = create_test_entity(5001, init_spatial, 10, 20);
    let key = world.spawn_entity(entity).expect("spawn succeeds");

    // 1. Verify MAX_STEP_SPEED_MPS clamp (VA 0x004a5a4f: speed clamped to 0x1F = 31)
    let step_capped = move_one_step(&init_spatial, 1000, 0, 100);
    // At speed 100 clamped to 31 MPS, next_spatial moves by MAX_STEP_SPEED_MPS = 31 * 1024 = 31744 subcell units
    assert_eq!(
        step_capped.next_spatial.dx_fixed,
        (MAX_STEP_SPEED_MPS as i32) * 1024
    );

    // 2. Send KnockBack with custom displacement speed 25 MPS/tick towards (50, 0)
    world
        .send_command(
            key,
            NpcCommand::KnockBack {
                target_mps_x: 50,
                target_mps_y: 0,
                speed: 25,
            },
        )
        .expect("send_command succeeds");

    let ent = world.get(key).unwrap();
    assert_eq!(ent.doing, NpcDoing::KnockBack);
    assert_eq!(ent.knockback_speed, 25);
    assert_eq!(ent.target_mps, Some((50, 0)));

    // While in flight, voluntary movement is blocked
    assert!(!world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 200,
                target_mps_y: 200,
            },
        )
        .unwrap());

    // Tick 1: moves by 25 MPS -> position x = 25
    world.step_entity_fsm(key).expect("fsm step succeeds");
    let ent_tick1 = world.get(key).unwrap();
    assert_eq!(ent_tick1.mps_pos().x, 25);
    assert_eq!(ent_tick1.doing, NpcDoing::KnockBack);
    // Still in flight: voluntary movement still blocked! (Not releasing after 1 tick)
    assert!(!world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 200,
                target_mps_y: 200,
            },
        )
        .unwrap());

    // Tick 2: reaches destination (50 MPS) -> snaps and transitions to Stand
    world.step_entity_fsm(key).expect("fsm step succeeds");
    let ent_arrived = world.get(key).unwrap();
    assert_eq!(ent_arrived.mps_pos().x, 50);
    assert_eq!(ent_arrived.doing, NpcDoing::Stand);
    assert_eq!(ent_arrived.target_mps, None);
    assert_eq!(ent_arrived.knockback_speed, 0);

    // Now voluntary Walk is accepted
    assert!(world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 200,
                target_mps_y: 200,
            },
        )
        .unwrap());
}

#[test]
fn action_frames_support_dynamic_clip_lengths_and_unlinked_fallback() {
    let mut world = create_test_world();
    let init_spatial = MapCellCoord::new(RegionCoord::new(0, 0), 2, 2);
    let entity = create_test_entity(5001, init_spatial, 10, 20);
    let key = world.spawn_entity(entity).expect("spawn succeeds");

    // 1. Explicit clip frame duration (e.g. 25 frames from KNpcRes animation clip metadata)
    world
        .send_command(
            key,
            NpcCommand::Attack {
                target_x: 100,
                target_y: 100,
                frames: Some(25),
            },
        )
        .expect("attack command succeeds");
    assert_eq!(world.get(key).unwrap().total_frames, 25);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Attack);

    // Step 24 ticks: still in Attack state
    for _ in 0..24 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
        assert_eq!(world.get(key).unwrap().doing, NpcDoing::Attack);
    }

    // 25th tick: completes animation and recovers to Stand
    world.step_entity_fsm(key).expect("fsm step succeeds");
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(key).unwrap().cur_frame, 0);

    // 2. Unlinked action fallback when frames is None
    world
        .send_command(
            key,
            NpcCommand::Cast {
                skill_id: 1,
                skill_level: 1,
                target_x: 100,
                target_y: 100,
                frames: None,
            },
        )
        .expect("cast command succeeds");
    assert_eq!(
        world.get(key).unwrap().total_frames,
        DEFAULT_UNLINKED_ACTION_FRAMES as u32
    );

    world
        .send_command(key, NpcCommand::Death { frames: None })
        .expect("death command succeeds");
    assert_eq!(
        world.get(key).unwrap().total_frames,
        DEFAULT_UNLINKED_ACTION_FRAMES as u32
    );
}

#[test]
fn diagonal_movement_reaches_exact_destination_without_residual_error() {
    let mut world = create_test_world();
    let init_spatial = MapCellCoord::new(RegionCoord::new(0, 0), 0, 0);
    let entity = create_test_entity(6001, init_spatial, 10, 20);
    let key = world.spawn_entity(entity).expect("spawn succeeds");

    assert_eq!(
        world.get(key).unwrap().mps_pos(),
        WorldMpsCoord::new(0, 0, 0)
    );

    // Issue Walk to diagonal target (100, 100) at speed 10 MPS/tick.
    // Euclidean distance is sqrt(100^2 + 100^2) = ~141.42 MPS.
    // At speed 10, this takes ceil(141.42 / 10) = 15 ticks.
    let accepted = world
        .send_command(
            key,
            NpcCommand::Walk {
                target_mps_x: 100,
                target_mps_y: 100,
            },
        )
        .expect("send_command succeeds");
    assert!(accepted);

    // Step intermediate ticks and verify subcell continuous progress
    world.step_entity_fsm(key).expect("fsm step succeeds");
    let ent_step1 = world.get(key).unwrap();
    assert_eq!(ent_step1.doing, NpcDoing::Walk);
    // Subcell offset reflects continuous trigonometry step:
    // dir 56 (SE): cos_q10 = 724, sin_q10 = 724. Step at speed 10 = 7240 fixed units = 7.07 MPS
    assert!(ent_step1.spatial.dx_fixed > 0);
    assert!(ent_step1.spatial.dy_fixed > 0);

    // Step until arrival (at most 20 ticks to guard against infinite loops)
    let mut arrived = false;
    for _ in 1..25 {
        world.step_entity_fsm(key).expect("fsm step succeeds");
        if world.get(key).unwrap().doing == NpcDoing::Stand {
            arrived = true;
            break;
        }
    }

    assert!(
        arrived,
        "Entity must reach diagonal destination and transition to Stand"
    );

    // Exact destination assertion: ZERO residual position error
    let final_ent = world.get(key).unwrap();
    assert_eq!(
        final_ent.mps_pos(),
        WorldMpsCoord::new(100, 100, 0),
        "Diagonal movement must land exactly on target coordinate without residual error"
    );
    assert_eq!(final_ent.doing, NpcDoing::Stand);
    assert_eq!(final_ent.target_mps, None);
    assert_eq!(final_ent.cur_frame, 0);
}

#[test]
fn npc_doing_blocks_client_move_matches_voluntary_move_gate() {
    let allowed = [
        NpcDoing::None,
        NpcDoing::Stand,
        NpcDoing::Walk,
        NpcDoing::Run,
        NpcDoing::None2,
        NpcDoing::Block,
        NpcDoing::Dodge,
    ];
    for state in allowed {
        assert!(
            !state.blocks_client_move(),
            "{state:?} should allow voluntary client MoveTo commands"
        );
    }

    let blocked = [
        NpcDoing::Jump,
        NpcDoing::Death,
        NpcDoing::Corpse,
        NpcDoing::Attack,
        NpcDoing::Cast,
        NpcDoing::Hurt,
        NpcDoing::Knockdown,
        NpcDoing::GetUp,
        NpcDoing::Hurt2,
        NpcDoing::SpecialSkill,
        NpcDoing::Special1,
        NpcDoing::Special2,
        NpcDoing::Special3,
        NpcDoing::RunAttack,
        NpcDoing::ManyAttack,
        NpcDoing::JumpAttack,
        NpcDoing::Revive,
        NpcDoing::Stall,
        NpcDoing::MovePos,
        NpcDoing::KnockBack,
        NpcDoing::Drag,
        NpcDoing::Special4,
        NpcDoing::RunAttackMagic,
        NpcDoing::Pet,
    ];
    for state in blocked {
        assert!(
            state.blocks_client_move(),
            "{state:?} should block voluntary client MoveTo commands"
        );
    }
}
