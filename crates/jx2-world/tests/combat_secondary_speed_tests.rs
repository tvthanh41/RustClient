//! `TASK-13-21-02`: Seam tests for `WorldState::secondary_speed_modifiers`
//! and `WorldState::try_chain_following_skill` secondary speed scaling.

use jx2_combat::{
    compute_scaled_burst_or_ankylose, compute_scaled_burst_or_ankylose_with_modifiers,
    SecondarySpeedModifiers, SkillCombatRow, SkillDef,
};
use jx2_protocol::combat::S2cSkillModifierRecord;
use jx2_protocol::npc::{PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ServerPacket, WireAttackTarget};
use jx2_render::coords::RegionCoord;
use jx2_world::{
    ActiveCastState, EntityKey, FiveElementSeries, NpcCommand, NpcDoing, NpcKind, NpcTemplate,
    NpcTemplateTable, SkillTable, WorldState, WorldSyncHandler,
};

const LOCAL_ID: u32 = 0x1001;
const REMOTE_ID: u32 = 0x2002;
const PARENT_SKILL_ID: u16 = 301;
const FOLLOW_SKILL_ID: u16 = 302;

fn test_templates() -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    table.insert(NpcTemplate {
        template_id: 1,
        name: "SpeedTester".to_string(),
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

fn spawn_local_and_remote_world() -> (WorldState, WorldSyncHandler, EntityKey, EntityKey) {
    let mut world = WorldState::new(test_templates());
    let reg = RegionCoord::new(0, 0);
    world.sync_world(1, reg.region_id(), 0);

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

    let remote = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: REMOTE_ID,
        position: PackedNpcPosition {
            mps_x: 128,
            mps_y: 160,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind: 5,
        series: 0,
        camp: 2,
        name: "RemoteHero".to_string(),
        ..Default::default()
    }));
    handler.handle_packet(&mut world, &remote, 0);

    let local_key = world.local_player.expect("local player spawned");
    let remote_key = world
        .get_by_dw_id(REMOTE_ID)
        .expect("remote player spawned");
    (world, handler, local_key, remote_key)
}

fn feed_speed_modifier_record(
    handler: &mut WorldSyncHandler,
    world: &mut WorldState,
    skill_id: u16,
    field_0: u16,
    field_2: u16,
) {
    let pkt = ServerPacket::SkillModifierSync(S2cSkillModifierRecord {
        skill_id: skill_id as i16,
        field_0,
        timing_adjust: 0,
        field_4: 0,
        field_6: 0,
        field_2,
        completion_byte: 0,
        field_c: 0,
    });
    handler.handle_packet(world, &pkt, 0);
}

#[test]
fn secondary_speed_modifiers_populates_roster_for_local_only_and_reads_entity_attrs() {
    let (mut world, mut handler, local_key, remote_key) = spawn_local_and_remote_world();
    feed_speed_modifier_record(&mut handler, &mut world, FOLLOW_SKILL_ID, 25, 40);

    let local_slot = (u32::from(FOLLOW_SKILL_ID) << 16) | 15;
    let remote_slot = (u32::from(FOLLOW_SKILL_ID) << 16) | 30;

    world.set_entity_attr(local_key, 0x97, -10);
    world.set_entity_attr(local_key, 0x98, -11);
    world.set_entity_attr(local_key, 0x93, 12);
    world.set_entity_attr(local_key, 0xa2, 13);
    world.set_entity_attr(local_key, 0x153, local_slot as i32);
    world.set_entity_attr(local_key, 0x154, 1);
    world.set_entity_attr(local_key, 0x155, 2);
    world.set_entity_attr(local_key, 0x156, 3);
    world.set_entity_attr(local_key, 0x157, 4);

    world.set_entity_attr(remote_key, 0x97, -20);
    world.set_entity_attr(remote_key, 0x98, -21);
    world.set_entity_attr(remote_key, 0x93, 22);
    world.set_entity_attr(remote_key, 0xa2, 23);
    world.set_entity_attr(remote_key, 0x153, remote_slot as i32);

    let local_mods = world.secondary_speed_modifiers(local_key, FOLLOW_SKILL_ID);
    assert_eq!(local_mods.skill_id, FOLLOW_SKILL_ID);
    assert_eq!(local_mods.player_skill_speed_bonus, 25);
    assert_eq!(local_mods.player_ankylose_speed_bonus, 40);
    assert_eq!(local_mods.attr_97_burst_slow, -10);
    assert_eq!(local_mods.attr_98_ankylose_neg, -11);
    assert_eq!(local_mods.attr_93_burst_neg, 12);
    assert_eq!(local_mods.attr_a2_ankylose_speed, 13);
    assert_eq!(local_mods.per_skill_speed_slots, [local_slot, 1, 2, 3, 4]);

    let remote_mods = world.secondary_speed_modifiers(remote_key, FOLLOW_SKILL_ID);
    assert_eq!(remote_mods.skill_id, FOLLOW_SKILL_ID);
    assert_eq!(remote_mods.player_skill_speed_bonus, 0);
    assert_eq!(remote_mods.player_ankylose_speed_bonus, 0);
    assert_eq!(remote_mods.attr_97_burst_slow, -20);
    assert_eq!(remote_mods.attr_98_ankylose_neg, -21);
    assert_eq!(remote_mods.attr_93_burst_neg, 22);
    assert_eq!(remote_mods.attr_a2_ankylose_speed, 23);
    assert_eq!(remote_mods.per_skill_speed_slots, [remote_slot, 0, 0, 0, 0]);
}

fn setup_following_chain_world(boosted: bool) -> (WorldState, EntityKey, SecondarySpeedModifiers) {
    let (mut world, mut handler, local_key, _) = spawn_local_and_remote_world();

    let mut skills = SkillTable::empty();
    skills.insert(SkillDef {
        id: PARENT_SKILL_ID,
        skill_type: 1,
        style1: 1,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    skills.insert_combat_row(
        PARENT_SKILL_ID,
        SkillCombatRow {
            burst_time: 10,
            burst_speed: 100,
            ankylose_time: 0,
            ankylose_speed: 100,
            following_skill_id: FOLLOW_SKILL_ID,
            following_skill_burst_mode: 0,
            following_skill_target_type: 0,
            ..Default::default()
        },
    );
    skills.insert(SkillDef {
        id: FOLLOW_SKILL_ID,
        skill_type: 1,
        style1: 1,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    skills.insert_combat_row(
        FOLLOW_SKILL_ID,
        SkillCombatRow {
            burst_time: 40,
            burst_speed: 100,
            ankylose_time: 40,
            ankylose_speed: 100,
            ..Default::default()
        },
    );
    world.skills = skills;

    if boosted {
        feed_speed_modifier_record(&mut handler, &mut world, FOLLOW_SKILL_ID, 25, 50);
        world.set_entity_attr(local_key, 0x97, -25);
        world.set_entity_attr(local_key, 0xa2, 50);
        let packed = (u32::from(FOLLOW_SKILL_ID) << 16) | 50;
        world.set_entity_attr(local_key, 0x153, packed as i32);
    }

    let mods = world.secondary_speed_modifiers(local_key, FOLLOW_SKILL_ID);
    let entity = world.get_mut(local_key).expect("local entity");
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: 128,
        target_y: 160,
        frames: Some(2),
    }));
    let cast_seq = entity.allocate_cast_seq();
    entity.active_cast = Some(ActiveCastState {
        skill_id: PARENT_SKILL_ID,
        skill_level: 1,
        target: WireAttackTarget::GroundMps { x: 128, y: 160 },
        release_frame: 1,
        total_frames: 2,
        released: false,
        cooldown_delay_ticks: 0,
        cast_seq,
        chain_depth: 0,
    });

    (world, local_key, mods)
}

#[test]
fn following_skill_chain_uses_secondary_speed_modifiers() {
    let (mut base_world, base_key, _) = setup_following_chain_world(false);
    let (mut boosted_world, boosted_key, boosted_mods) = setup_following_chain_world(true);

    base_world.step_single_tick(1);
    base_world.step_single_tick(2);
    boosted_world.step_single_tick(1);
    boosted_world.step_single_tick(2);

    let base_entity = base_world.get(base_key).expect("base entity");
    let boosted_entity = boosted_world.get(boosted_key).expect("boosted entity");
    assert_eq!(base_entity.doing, NpcDoing::Attack);
    assert_eq!(boosted_entity.doing, NpcDoing::Attack);

    let base_cast = base_entity.active_cast.expect("base chained cast");
    let boosted_cast = boosted_entity.active_cast.expect("boosted chained cast");
    assert_eq!(base_cast.skill_id, FOLLOW_SKILL_ID);
    assert_eq!(boosted_cast.skill_id, FOLLOW_SKILL_ID);

    let expected_base_burst = compute_scaled_burst_or_ankylose(40, 1, 1, false, 100, 100, 0).max(1);
    let expected_base_ankylose =
        compute_scaled_burst_or_ankylose(40, 1, 1, true, 100, 100, 0).max(0);
    assert_eq!(base_cast.release_frame, expected_base_burst as u32);
    assert_eq!(
        base_cast.total_frames,
        (expected_base_burst + expected_base_ankylose) as u32
    );

    let expected_boosted_burst = compute_scaled_burst_or_ankylose_with_modifiers(
        40,
        1,
        1,
        false,
        100,
        100,
        0,
        &boosted_mods,
    )
    .max(1);
    let expected_boosted_ankylose =
        compute_scaled_burst_or_ankylose_with_modifiers(40, 1, 1, true, 100, 100, 0, &boosted_mods)
            .max(0);

    assert_eq!(boosted_cast.release_frame, expected_boosted_burst as u32);
    assert_eq!(
        boosted_cast.total_frames,
        (expected_boosted_burst + expected_boosted_ankylose) as u32
    );
    assert!(boosted_cast.release_frame < base_cast.release_frame);
    assert!(boosted_cast.total_frames < base_cast.total_frames);
}
