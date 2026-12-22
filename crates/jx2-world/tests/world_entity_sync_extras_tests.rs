//! Seam tests for `S2C 0x23` and `S2C 0x24` unread-field wiring (`TASK-11-08-01`).

use jx2_protocol::npc::{PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket, WireAttackTarget};
use jx2_world::world::{decode_feature_flags, FEATURE_FLAG_MASKS};
use jx2_world::{
    FiveElementSeries, NpcDoing, NpcKind, NpcTemplate, NpcTemplateTable, RegionCoord, WorldState,
    WorldSyncHandler,
};

fn test_templates() -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    table.insert(NpcTemplate {
        template_id: 4,
        name: "WoodDummy".to_string(),
        kind: NpcKind::MonsterLow,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 120,
        walk_speed: 6,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "木人桩".to_string(),
        replace_res: String::new(),
    });
    table
}

fn test_world() -> WorldState {
    let mut world = WorldState::new(test_templates());
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    world
}

fn deliver(
    world: &mut WorldState,
    handler: &mut WorldSyncHandler,
    packet: ServerPacket,
    tick: u64,
) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&packet)
        .expect("packet should encode");
    let decoded = dispatcher.decode_s2c(&bytes).expect("packet should decode");
    handler.handle_packet(world, &decoded, tick);
}

fn base_player_sync(player_id: u32) -> S2cPlayerNormalSync {
    S2cPlayerNormalSync {
        player_id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 10,
        camp: 1,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 10,
        stat_17: 10,
        stat_19: 10,
        stat_1b: 10,
        stat_1d: 10,
        field_1f: 1000,
        life: 800,
        field_27: 500,
        mana: 500,
        field_2f: 0,
        attr_11_raw: 100,
        field_33: 0,
        map_x: 64,
        map_y: 64,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "Hero".to_string(),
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
    }
}

fn base_npc_sync(id: u32, kind: u8) -> S2cNpcNormalSync {
    S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 64,
            mps_y: 64,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: (4 << 16) | 1,
        kind,
        series: 0,
        state_byte: 1,
        camp: 1,
        name: "Target".to_string(),
        ..Default::default()
    }
}

#[test]
fn s2c_0x23_writes_unread_attrs_and_global_feature_flags() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    assert_eq!(
        FEATURE_FLAG_MASKS,
        [0x01, 0x02, 0x04, 0x10, 0x20, 0x40, 0x80]
    );
    assert_eq!(decode_feature_flags(0x08), [false; 7]);
    assert_eq!(decode_feature_flags(0xF7), [true; 7]);

    let mut spawn = base_player_sync(1001);
    spawn.field_2f = (-12i16) as u16;
    spawn.field_33 = (-345i16) as u16;
    spawn.stat_f9 = 111;
    spawn.stat_101 = 222;
    spawn.stat_109 = 333;
    spawn.feature_flags = 0x01 | 0x08 | 0x10 | 0x80;

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerNormalSync(Box::new(spawn)),
        1,
    );

    let key = world.local_player.expect("local player should spawn");
    assert_eq!(world.entity_attr(key, 0x38b0), Some(-12));
    assert_eq!(world.entity_attr(key, 0x38c4), Some(-345));
    assert_eq!(world.entity_attr(key, 0x38cc), Some(111));
    assert_eq!(world.entity_attr(key, 0x38d4), Some(222));
    assert_eq!(world.entity_attr(key, 0x38d8), Some(333));
    assert_eq!(
        world.global_feature_flags(),
        [true, false, false, true, false, false, true]
    );

    let mut update = base_player_sync(1001);
    update.field_2f = 55;
    update.field_33 = (-7i16) as u16;
    update.stat_f9 = 444;
    update.stat_101 = 555;
    update.stat_109 = 666;
    update.feature_flags = 0x02 | 0x04 | 0x08 | 0x20 | 0x40;

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerNormalSync(Box::new(update)),
        2,
    );

    assert_eq!(world.entity_attr(key, 0x38b0), Some(55));
    assert_eq!(world.entity_attr(key, 0x38c4), Some(-7));
    assert_eq!(world.entity_attr(key, 0x38cc), Some(444));
    assert_eq!(world.entity_attr(key, 0x38d4), Some(555));
    assert_eq!(world.entity_attr(key, 0x38d8), Some(666));
    assert_eq!(
        world.global_feature_flags(),
        [false, true, true, false, true, true, false]
    );

    let mut promote = base_npc_sync(2002, 5);
    promote.name = "RemoteHero".to_string();
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(promote)),
        3,
    );
    let mut promote_player = base_player_sync(2002);
    promote_player.field_2f = (-1i16) as u16;
    promote_player.field_33 = 99;
    promote_player.stat_f9 = 7;
    promote_player.stat_101 = 8;
    promote_player.stat_109 = 9;
    promote_player.feature_flags = 0x08;
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerNormalSync(Box::new(promote_player)),
        4,
    );
    let pkey = world.get_by_dw_id(2002).expect("promoted player exists");
    assert_eq!(world.entity_attr(pkey, 0x38b0), Some(-1));
    assert_eq!(world.entity_attr(pkey, 0x38c4), Some(99));
    assert_eq!(world.entity_attr(pkey, 0x38cc), Some(7));
    assert_eq!(world.entity_attr(pkey, 0x38d4), Some(8));
    assert_eq!(world.entity_attr(pkey, 0x38d8), Some(9));
    assert_eq!(world.global_feature_flags(), [false; 7]);
}

#[test]
fn s2c_0x24_writes_stats_aux_and_active_title() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerNormalSync(Box::new(base_player_sync(1001))),
        1,
    );

    let mut p = base_npc_sync(2001, 5);
    p.stats_3d_41 = [
        11,
        22,
        (-300i16).to_le_bytes()[0],
        (-300i16).to_le_bytes()[1],
        44,
    ];
    p.aux_flags_57_5d[2] = (-5i8) as u8;
    p.aux_flags_57_5d[3..7].copy_from_slice(&1001u32.to_le_bytes());
    p.tong_banner_raw = 0xaa00_0000;

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(p.clone())),
        2,
    );

    let key = world.get_by_dw_id(2001).expect("npc 2001 should exist");
    assert_eq!(world.entity_attr(key, 0x99), Some(11));
    assert_eq!(world.entity_attr(key, 0x9a), Some(22));
    assert_eq!(world.entity_attr(key, 0x2d), Some(-300));
    assert_eq!(world.entity_attr(key, 0x9f), Some(44));
    assert_eq!(world.npc_res_aux(key), Some((-5, 0)));
    assert_eq!(world.get(key).unwrap().active_title, None);
    assert!(!world.get(key).unwrap().custom_text_title_enabled);

    p.aux_flags_57_5d[2] = 7;
    p.aux_flags_57_5d[3..7].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    p.tong_banner_raw = 0x00ff_ffff;
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(p.clone())),
        3,
    );
    assert_eq!(world.npc_res_aux(key), Some((7, 0x1234_5678)));
    assert!(world.get(key).unwrap().custom_text_title_enabled);
    assert_eq!(world.get(key).unwrap().active_title, Some((0xff, 0xffff)));

    p.tong_banner_raw = (0x03u32 << 16) | 0x0123;
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(p)),
        4,
    );
    assert!(!world.get(key).unwrap().custom_text_title_enabled);
    assert_eq!(world.get(key).unwrap().active_title, Some((0x03, 0x0123)));
}

#[test]
fn s2c_0x24_initial_attack_forwards_all_five_command_params() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    let mut attack = base_npc_sync(3001, 3);
    attack.state_byte = 7; // INITIAL_DOING_TABLE[7] == 3 (Attack)
    let skill_id: u32 = 42;
    let skill_level: u32 = 5;
    attack.command_params = [
        -1,
        9001,
        ((skill_level << 16) | skill_id) as i32,
        0x000c_0001,
        77,
    ];

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(attack)),
        1,
    );

    let key = world.get_by_dw_id(3001).expect("npc 3001 should exist");
    let entity = world.get(key).unwrap();
    assert_eq!(entity.initial_command_id, 3);
    assert_eq!(entity.doing, NpcDoing::Attack);
    assert_eq!(
        entity.initial_command_params,
        [
            -1,
            9001,
            ((skill_level << 16) | skill_id) as i32,
            0x000c_0001,
            77
        ]
    );
    assert_eq!(entity.last_skill_id, 42);
    assert_eq!(entity.last_skill_level, 5);
    assert_eq!(
        entity.last_attack_target,
        Some(WireAttackTarget::EntityId(9001))
    );
    let cast = entity.active_cast.expect("active_cast should be populated");
    assert_eq!(cast.skill_id, 42);
    assert_eq!(cast.skill_level, 5);
    assert_eq!(cast.target, WireAttackTarget::EntityId(9001));

    let mut non_attack = base_npc_sync(3002, 3);
    non_attack.state_byte = 1; // INITIAL_DOING_TABLE[1] == 2 (Stand)
    non_attack.command_params = [10, 20, 30, 40, 50];

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(non_attack)),
        2,
    );

    let key2 = world.get_by_dw_id(3002).expect("npc 3002 should exist");
    let entity2 = world.get(key2).unwrap();
    assert_eq!(entity2.initial_command_id, 2);
    assert_eq!(entity2.initial_command_params, [10, 20, 30, 0, 0]);
}
