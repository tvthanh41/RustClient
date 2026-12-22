//! `TASK-13-21-01`: Seam tests for `WorldState::cooldown_equipment_modifiers`,
//! `WorldState::record_local_skill_cooldown_with_roll`, rush-snap cooldown recording,
//! and leap `Special3` cooldown recording.

use jx2_combat::{SkillCombatRow, SkillDef};
use jx2_nav::ObstacleGrid;
use jx2_protocol::combat::S2cSkillModifierRecord;
use jx2_protocol::npc::{PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::ServerPacket;
use jx2_render::coords::{RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};
use jx2_world::{
    ActiveCastState, EntityKey, FiveElementSeries, NpcCommand, NpcDoing, NpcKind, NpcTemplate,
    NpcTemplateTable, RushState, SkillTable, WorldState, WorldSyncHandler,
};

const LOCAL_ID: u32 = 0x1001;
const TARGET_ID: u32 = 0x2001;

fn empty_region_cells() -> [[u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize] {
    [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize]
}

fn test_templates() -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    table.insert(NpcTemplate {
        template_id: 1,
        name: "CooldownTester".to_string(),
        kind: NpcKind::Player,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 1000,
        walk_speed: 8,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "man".to_string(),
        replace_res: String::new(),
    });
    table
}

fn spawn_local_world() -> (WorldState, WorldSyncHandler, EntityKey) {
    let mut world = WorldState::new(test_templates());
    let reg = RegionCoord::new(0, 0);
    world.sync_world(1, reg.region_id(), 0);
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, empty_region_cells());
    grid.insert_raw_region(RegionCoord::new(1, 0), empty_region_cells());
    world.set_obstacle_grid(Some(grid));

    let mut handler = WorldSyncHandler::new();
    let local = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: LOCAL_ID,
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
        life: 1000,
        field_27: 0,
        mana: 1000,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 64,
        map_y: 160,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "LocalHero".to_string(),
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
    }));
    handler.handle_packet(&mut world, &local, 0);
    let key = world.local_player.expect("local player spawned");
    (world, handler, key)
}

fn feed_timing_adjust(
    handler: &mut WorldSyncHandler,
    world: &mut WorldState,
    skill_id: u16,
    timing_adjust: i16,
) {
    let pkt = ServerPacket::SkillModifierSync(S2cSkillModifierRecord {
        skill_id: skill_id as i16,
        field_0: 0,
        timing_adjust,
        field_4: 0,
        field_6: 0,
        field_2: 0,
        completion_byte: 0,
        field_c: 0,
    });
    handler.handle_packet(world, &pkt, 0);
}

#[test]
fn cooldown_equipment_modifiers_reads_local_attrs_and_timing_adjust() {
    let (mut world, mut handler, key) = spawn_local_world();
    const SKILL_ID: u16 = 310;
    let red_packed = ((u32::from(SKILL_ID)) << 16) | 3;
    let ext_packed = ((u32::from(SKILL_ID)) << 16) | 5;

    world.set_entity_attr(key, 0x16f, 25);
    world.set_entity_attr(key, 0x14d, red_packed as i32);
    world.set_entity_attr(key, 0x1ee, ext_packed as i32);
    world.set_entity_attr(key, 0x3c, -10);
    world.set_entity_attr(key, 0x96, 2);
    world.set_entity_attr(key, 0x7c, 4);
    feed_timing_adjust(&mut handler, &mut world, SKILL_ID, 4);

    let mods = world.cooldown_equipment_modifiers(SKILL_ID);
    assert_eq!(mods.instant_reset_chance, 25);
    assert_eq!(mods.skill_cd_reduction_slots[0], red_packed);
    assert_eq!(mods.skill_cd_reduction_slots[1..], [0; 5]);
    assert_eq!(mods.skill_cd_extension_slots[0], ext_packed);
    assert_eq!(mods.skill_cd_extension_slots[1..], [0; 4]);
    assert_eq!(mods.global_pct_modifier, -10);
    assert_eq!(mods.global_flat_reduction, 2);
    assert_eq!(mods.style10_flat_reduction, 4);
    assert_eq!(mods.skill_timing_adjust, 4);
}

#[test]
fn record_local_skill_cooldown_subtracts_timing_adjust_and_gates_style10_and_reset() {
    const NORMAL_SKILL: u16 = 311;
    const STYLE10_SKILL: u16 = 312;
    let (mut world, mut handler, key) = spawn_local_world();
    world.skills.insert(SkillDef {
        id: NORMAL_SKILL,
        skill_type: 2,
        style1: 1,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    world.skills.insert(SkillDef {
        id: STYLE10_SKILL,
        skill_type: 2,
        style1: 10,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });

    // (a) Positive timing_adjust reduces remaining ticks instead of adding.
    feed_timing_adjust(&mut handler, &mut world, NORMAL_SKILL, 4);
    assert!(!world.record_local_skill_cooldown_with_roll(NORMAL_SKILL, 100, 0, 20, 99));
    assert_eq!(
        world
            .cooldowns
            .remaining_ticks(NORMAL_SKILL, 100, &world.skill_mutex),
        16
    );

    // (b) & (c) 0x14d reduces (-3), 0x1ee extends (+5), 0x96 reduces (-2), 0x3c scales (100 - 10)%,
    // and 0x7c (-4) applies only when style1 == 10.
    // Normal: 20 * 90 / 100 = 18; flat = -4 - 3 + 5 - 2 = -4 -> 14.
    world.set_entity_attr(key, 0x14d, (((u32::from(NORMAL_SKILL)) << 16) | 3) as i32);
    world.set_entity_attr(key, 0x1ee, (((u32::from(NORMAL_SKILL)) << 16) | 5) as i32);
    world.set_entity_attr(key, 0x96, 2);
    world.set_entity_attr(key, 0x3c, -10);
    world.set_entity_attr(key, 0x7c, 4);
    assert!(!world.record_local_skill_cooldown_with_roll(NORMAL_SKILL, 200, 0, 20, 99));
    assert_eq!(
        world
            .cooldowns
            .remaining_ticks(NORMAL_SKILL, 200, &world.skill_mutex),
        14
    );

    // Style10: 20 * 90 / 100 = 18; flat = -2 (0x96) - 4 (0x7c) = -6 -> 12.
    assert!(!world.record_local_skill_cooldown_with_roll(STYLE10_SKILL, 200, 0, 20, 99));
    assert_eq!(
        world
            .cooldowns
            .remaining_ticks(STYLE10_SKILL, 200, &world.skill_mutex),
        12
    );

    // (d) 0x16f instant-reset triggers when roll < chance and does not when roll >= chance.
    world.set_entity_attr(key, 0x16f, 40);
    assert!(world.record_local_skill_cooldown_with_roll(NORMAL_SKILL, 300, 0, 20, 39));
    assert_eq!(
        world
            .cooldowns
            .remaining_ticks(NORMAL_SKILL, 300, &world.skill_mutex),
        0
    );
    assert!(!world.record_local_skill_cooldown_with_roll(NORMAL_SKILL, 300, 0, 20, 40));
    assert_eq!(
        world
            .cooldowns
            .remaining_ticks(NORMAL_SKILL, 300, &world.skill_mutex),
        14
    );
}

#[test]
fn rush_snap_and_leap_special3_record_cooldown_with_equipment_modifiers() {
    let (mut world, mut handler, key) = spawn_local_world();
    let tsv = concat!(
        "ID\tType\tBurstTime\tBurstSpeed\tAnkyloseTime\tAnkyloseSpeed\tDefaultAttrib1\tDefaultValue1\n",
        "20\t7\t8\t30\t8\t20\tskill_cast_interval\t20\n",
    );
    world.skills = SkillTable::parse(tsv.as_bytes());
    const RUSH_SKILL: u16 = 320;
    world.skills.insert(SkillDef {
        id: RUSH_SKILL,
        skill_type: 2,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    world.skills.insert_combat_row(
        RUSH_SKILL,
        SkillCombatRow {
            default_attribs: vec![("skill_cast_interval".to_string(), 20)],
            ..SkillCombatRow::default()
        },
    );

    // Spawn a target within rush snap distance (< 64 mps) of local player (64, 160).
    let target_pkt = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: TARGET_ID,
        position: PackedNpcPosition {
            mps_x: 96,
            mps_y: 160,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: (1 << 16) | 1,
        kind: 5,
        series: 0,
        state_byte: 1,
        camp: 2,
        name: "RushTarget".to_string(),
        ..Default::default()
    }));
    handler.handle_packet(&mut world, &target_pkt, 0);

    // Set positive timing_adjust and global flat reduction attr[0x96] = 2.
    feed_timing_adjust(&mut handler, &mut world, RUSH_SKILL, 5);
    feed_timing_adjust(&mut handler, &mut world, 20, 5);
    world.set_entity_attr(key, 0x96, 2);

    // 1. Rush snap path (`end_rush_and_snap_to_release`): base 20 - 5 (timing) - 2 (0x96) = 13 (+ action_offset).
    if let Some(entity) = world.get_mut(key) {
        entity.doing = NpcDoing::Attack;
        entity.cur_frame = 0;
        entity.total_frames = 10;
        entity.active_cast = Some(ActiveCastState {
            skill_id: RUSH_SKILL,
            skill_level: 1,
            target: jx2_protocol::WireAttackTarget::EntityId(TARGET_ID),
            release_frame: 5,
            total_frames: 10,
            released: false,
            cooldown_delay_ticks: 20,
            cast_seq: 1,
            chain_depth: 0,
        });
        entity.rush = Some(RushState {
            speed_mps_per_tick: 10,
            allow_pass_target: false,
            target_mps: (96, 160),
        });
    }
    world.current_tick = 100;
    world.step_entity_fsm(key).expect("rush tick");
    let rush_remaining =
        world
            .cooldowns
            .remaining_ticks(RUSH_SKILL, world.current_tick, &world.skill_mutex);
    // action_offset = total_frames(10) - release_frame(5) = 5; delay = 20 - 5 - 2 = 13 -> 18.
    assert_eq!(rush_remaining, 18);

    // Clear active cast/rush so leap Special3 can run cleanly.
    if let Some(entity) = world.get_mut(key) {
        entity.active_cast = None;
        entity.rush = None;
        entity.doing = NpcDoing::Stand;
    }

    // 2. Leap Special3 completion path (`step_leap_phase` for skill_type == 7):
    // base 20 - 5 (timing) - 2 (0x96) = 13 (action_offset = 0).
    let accepted = world
        .send_command(
            key,
            NpcCommand::Leap {
                skill_id: 20,
                skill_level: 1,
                skill_type: 7,
                target_x: 184,
                target_y: 160,
                up_frames: 8,
                down_frames: 8,
                speed: 30,
            },
        )
        .expect("send leap command");
    assert!(accepted);
    if let Some(entity) = world.get_mut(key) {
        entity.active_cast = Some(ActiveCastState {
            skill_id: 20,
            skill_level: 1,
            target: jx2_protocol::WireAttackTarget::GroundMps { x: 184, y: 160 },
            release_frame: 8,
            total_frames: 20,
            released: true,
            cooldown_delay_ticks: 20,
            cast_seq: 2,
            chain_depth: 0,
        });
    }
    let mut completed = false;
    for _ in 0..80 {
        world.current_tick += 1;
        world.step_entity_fsm(key).expect("leap tick");
        if world.get(key).is_some_and(|e| e.leap.is_none()) {
            completed = true;
            break;
        }
    }
    assert!(completed, "leap Special3 must complete");
    assert_eq!(
        world
            .cooldowns
            .remaining_ticks(20, world.current_tick, &world.skill_mutex),
        13
    );
}
