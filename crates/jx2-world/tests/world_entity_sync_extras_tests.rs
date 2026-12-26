//! Integration tests for S2C 0x23/0x24/0x25/0x26 world entity sync and FSM parity.

use jx2_protocol::npc::{
    NpcCommandKind, PackedNpcPosition, S2cNpcCommandSync, S2cNpcNormalSync, S2cNpcPlayerSync,
    S2cNpcPosMinSync, S2cNpcSecondarySync,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket, WireAttackTarget};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::world::{decode_feature_flags, FEATURE_FLAG_MASKS};
use jx2_world::{
    visibility::{can_see_concealed, ConcealmentAccess},
    CounterpartLookup, FiveElementSeries, NpcDoing, NpcKind, NpcTemplate, NpcTemplateTable,
    OverheadBubbleTrigger, RegionCoord, SkillTable, WorldState, WorldSyncHandler,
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

#[test]
fn s2c_0x25_alive_mismatch_dispatches_death_and_corpse_without_unhandled_count() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(base_npc_sync(4001, 3))),
        1,
    );
    let key = world.get_by_dw_id(4001).expect("npc 4001 should exist");
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);

    let pos_min = |flags1: u16| {
        ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: 4001,
            position: PackedNpcPosition {
                mps_x: 64,
                mps_y: 64,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1,
            flags2: 0,
        })
    };

    // Alive locally, dead on wire -> Death.
    deliver(&mut world, &mut handler, pos_min(0), 2);
    assert_eq!(handler.stats.unhandled_subcommands, 0);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Death);

    // Dead locally, alive on wire -> Corpse.
    deliver(&mut world, &mut handler, pos_min(1 << 4), 3);
    assert_eq!(handler.stats.unhandled_subcommands, 0);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Corpse);
}

#[test]
fn s2c_0x25_non_local_catchup_respects_run_mode() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(base_npc_sync(4002, 3))),
        1,
    );
    let key = world.get_by_dw_id(4002).expect("npc 4002 should exist");

    let pos_min = |mps_x: u32| {
        ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: 4002,
            position: PackedNpcPosition {
                mps_x,
                mps_y: 64,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 1 << 4,
            flags2: 0,
        })
    };

    {
        let entity = world.get_mut(key).unwrap();
        entity.doing = NpcDoing::None;
        entity.run_mode = false;
    }
    deliver(&mut world, &mut handler, pos_min(64 + 100), 2);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Walk);

    {
        let entity = world.get_mut(key).unwrap();
        entity.doing = NpcDoing::None;
        entity.run_mode = true;
    }
    deliver(&mut world, &mut handler, pos_min(64 + 100), 3);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Run);
}

#[test]
fn s2c_0x26_doing_22_23_24_without_target_mps_no_fake_displacement() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(base_npc_sync(4003, 3))),
        1,
    );
    let key = world.get_by_dw_id(4003).expect("npc 4003 should exist");
    let start_mps = world.get(key).unwrap().mps_pos();

    let send_cmd = |world: &mut WorldState,
                    handler: &mut WorldSyncHandler,
                    cmd_id: u8,
                    param_x: i32,
                    param_y: i32,
                    param_z: i32,
                    skill_params: Option<(i32, i32)>,
                    tick: u64| {
        deliver(
            world,
            handler,
            ServerPacket::NpcCommandSync(S2cNpcCommandSync {
                npc_id: 4003,
                cmd_kind: NpcCommandKind::from(cmd_id),
                param_x,
                param_y,
                param_z,
                extra: 0,
                skill_params,
            }),
            tick,
        );
    };

    // MovePos (0x15 -> doing 22): stays active until frame completion then Stand, no displacement.
    send_cmd(&mut world, &mut handler, 0x15, 999, 888, 777, None, 2);
    {
        let e = world.get_mut(key).unwrap();
        assert_eq!(e.doing, NpcDoing::MovePos);
        assert_eq!(e.target_mps, None);
        assert_eq!(e.initial_command_params, [0; 5]);
        e.cur_frame = 0;
        e.total_frames = 2;
    }
    world.step_entity_fsm(key).unwrap();
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::MovePos);
    assert_eq!(world.get(key).unwrap().mps_pos(), start_mps);
    world.step_entity_fsm(key).unwrap();
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(key).unwrap().mps_pos(), start_mps);

    // Drag (0x17 -> doing 24): records [param_x, param4], stays active until frame completion then Stand, no displacement.
    send_cmd(
        &mut world,
        &mut handler,
        0x17,
        501,
        502,
        503,
        Some((504, 505)),
        3,
    );
    {
        let e = world.get_mut(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Drag);
        assert_eq!(e.target_mps, None);
        assert_eq!(e.initial_command_params, [501, 0, 0, 504, 0]);
        e.cur_frame = 0;
        e.total_frames = 2;
    }
    world.step_entity_fsm(key).unwrap();
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Drag);
    assert_eq!(world.get(key).unwrap().mps_pos(), start_mps);
    world.step_entity_fsm(key).unwrap();
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(key).unwrap().mps_pos(), start_mps);

    // KnockBack (0x16 -> doing 23) with target_mps == None: records skill_id + param_x, stays in KnockBack across ticks without moving.
    send_cmd(&mut world, &mut handler, 0x16, 42, 999, 888, None, 4);
    {
        let e = world.get_mut(key).unwrap();
        assert_eq!(e.doing, NpcDoing::KnockBack);
        assert_eq!(e.target_mps, None);
        assert_eq!(e.last_skill_id, 42);
        assert_eq!(e.initial_command_params, [42, 0, 0, 0, 0]);
        e.cur_frame = 0;
        e.total_frames = 1;
    }
    for _ in 0..3 {
        world.step_entity_fsm(key).unwrap();
        assert_eq!(world.get(key).unwrap().doing, NpcDoing::KnockBack);
        assert_eq!(world.get(key).unwrap().mps_pos(), start_mps);
    }

    // Param forwarding for 0x0f, 0x11, 0x14, 0x1d.
    world.get_mut(key).unwrap().doing = NpcDoing::Stand;
    send_cmd(&mut world, &mut handler, 0x0f, 11, 12, 13, None, 5);
    assert_eq!(
        world.get(key).unwrap().initial_command_params,
        [11, 12, 0, 0, 0]
    );

    world.get_mut(key).unwrap().doing = NpcDoing::Stand;
    send_cmd(&mut world, &mut handler, 0x11, 21, 22, 23, None, 6);
    assert_eq!(
        world.get(key).unwrap().initial_command_params,
        [21, 22, 23, 0, 0]
    );

    world.get_mut(key).unwrap().doing = NpcDoing::Stand;
    send_cmd(&mut world, &mut handler, 0x14, 31, 32, 33, None, 7);
    assert_eq!(
        world.get(key).unwrap().initial_command_params,
        [31, 0, 33, 0, 0]
    );

    world.get_mut(key).unwrap().doing = NpcDoing::Stand;
    send_cmd(&mut world, &mut handler, 0x1d, 41, 42, 43, None, 8);
    assert_eq!(
        world.get(key).unwrap().initial_command_params,
        [41, 0, 0, 0, 0]
    );
}

#[allow(clippy::too_many_arguments)]
fn send_secondary(
    world: &mut WorldState,
    handler: &mut WorldSyncHandler,
    id: u32,
    cmd_state: u8,
    param1: i32,
    param2: i32,
    param3: i32,
    flag: u8,
    tick: u64,
) {
    deliver(
        world,
        handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id,
            cmd_state,
            param1,
            param2,
            param3,
            flag,
        }),
        tick,
    );
}

fn test_skills_with_burst_res(tag: &str) -> SkillTable {
    let root = std::env::temp_dir().join(format!("jx2_task_11_08_03_{tag}_{}", std::process::id()));
    let skill_dir = root.join("settings").join("skill");
    std::fs::create_dir_all(&skill_dir).expect("create temp skill dir");
    let skills_tsv = concat!(
        "ID\tName\tType\tStyle1\tMaxLevel\tMaxExpandLevel\n",
        "42\tBurstSkill42\t1\t2\t10\t10\n",
        "99\tType25Skill99\t25\t2\t10\t10\n",
    );
    let skill_res_tsv = concat!(
        "ID\tName\tLauncherBurstSFX_1\tLauncherBurstSFXPos_1\tLauncherBurstSFXWaittime_1\n",
        "42\tBurstSkill42\ttest_burst_42.3e\t1\t0\n",
        "99\tType25Skill99\ttest_burst_99.3e\t1\t0\n",
    );
    std::fs::write(skill_dir.join("skills.txt"), skills_tsv.as_bytes()).expect("write skills.txt");
    std::fs::write(skill_dir.join("skill_res.txt"), skill_res_tsv.as_bytes())
        .expect("write skill_res.txt");
    let vfs = VirtualFileSystem::new(&root, FindFileMode::DiskFirst);
    let skills = SkillTable::from_vfs(&vfs).expect("SkillTable::from_vfs");
    let _ = std::fs::remove_dir_all(&root);
    skills
}

#[test]
fn s2c_0x27_cmd2_enforces_14_state_and_attr_gates() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(base_npc_sync(5001, 3))),
        1,
    );
    let key = world.get_by_dw_id(5001).expect("npc 5001 should exist");

    // Allowed from Stand when param1 > 0.
    world.get_mut(key).unwrap().doing = NpcDoing::Stand;
    send_secondary(&mut world, &mut handler, 5001, 2, 7, 0, 0, 1, 2);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::SpecialSkill);

    // param1 <= 0 does not trigger SpecialSkill even from Stand.
    world.get_mut(key).unwrap().doing = NpcDoing::Stand;
    send_secondary(&mut world, &mut handler, 5001, 2, 0, 0, 0, 1, 3);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);

    // Blocked in all 14 legacy states.
    let blocked_states = [
        NpcDoing::Walk,
        NpcDoing::Death,
        NpcDoing::Attack,
        NpcDoing::Cast,
        NpcDoing::Hurt,
        NpcDoing::Knockdown,
        NpcDoing::GetUp,
        NpcDoing::SpecialSkill,
        NpcDoing::Special1,
        NpcDoing::Special2,
        NpcDoing::Special3,
        NpcDoing::RunAttack,
        NpcDoing::Stall,
        NpcDoing::RunAttackMagic,
    ];
    for (idx, state) in blocked_states.into_iter().enumerate() {
        {
            let e = world.get_mut(key).unwrap();
            e.doing = state;
            e.attr_c2 = 0;
        }
        world.set_entity_attr(key, 0xa8, 0);
        send_secondary(
            &mut world,
            &mut handler,
            5001,
            2,
            1,
            0,
            0,
            1,
            10 + idx as u64,
        );
        assert_eq!(
            world.get(key).unwrap().doing,
            state,
            "cmd_state 2 must be blocked in {state:?}"
        );
    }

    // Blocked when attr_c2 & 1 != 0.
    {
        let e = world.get_mut(key).unwrap();
        e.doing = NpcDoing::Stand;
        e.attr_c2 = 1;
    }
    send_secondary(&mut world, &mut handler, 5001, 2, 1, 0, 0, 1, 30);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);

    // Blocked when attr 0xa8 >> 6 == 2 (0x80).
    {
        let e = world.get_mut(key).unwrap();
        e.doing = NpcDoing::Stand;
        e.attr_c2 = 0;
    }
    world.set_entity_attr(key, 0xa8, 0x80);
    send_secondary(&mut world, &mut handler, 5001, 2, 1, 0, 0, 1, 31);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Stand);
}

#[test]
fn s2c_0x27_cmd7_cmd8_cmd0a_live_handlers_no_attr_sink() {
    let mut world = test_world();
    world.skills = test_skills_with_burst_res("cmd7_8_0a");
    let mut handler = WorldSyncHandler::default();

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerNormalSync(Box::new(base_player_sync(1001))),
        1,
    );
    let local_key = world.local_player.expect("local player should spawn");

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(base_npc_sync(5002, 3))),
        2,
    );
    let npc_key = world.get_by_dw_id(5002).expect("npc 5002 should exist");

    // cmd_state == 7 queues OverheadBubbleTrigger without writing 0x2_0007.
    send_secondary(&mut world, &mut handler, 5002, 7, 123, 456, 0, 1, 3);
    assert_eq!(
        world.drain_overhead_bubble_triggers(),
        vec![OverheadBubbleTrigger {
            entity_dw_id: 5002,
            param1: 123,
            param2: 456,
            tick: 3,
        }]
    );
    assert_eq!(world.entity_attr(npc_key, 0x2_0007), None);

    // cmd_state == 8 skips local-player burst when param2 == 1 && flag != 0.
    {
        let e = world.get_mut(local_key).unwrap();
        e.doing = NpcDoing::Attack;
        e.active_cast = Some(jx2_world::ActiveCastState {
            skill_id: 42,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 64, y: 64 },
            release_frame: 10,
            total_frames: 20,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }
    send_secondary(&mut world, &mut handler, 1001, 8, 42, 1, 0, 1, 4);
    assert!(world.skill_effects().is_empty());
    assert_eq!(world.entity_attr(local_key, 0x2_0008), None);

    // cmd_state == 8 fires when Attack + matching skill_id and param2 != 1.
    send_secondary(&mut world, &mut handler, 1001, 8, 42, 0, 0, 1, 5);
    assert_eq!(world.skill_effects().len(), 1);
    assert_eq!(world.entity_attr(local_key, 0x2_0008), None);

    // Non-matching skill_id does not fire burst on npc_key.
    {
        let e = world.get_mut(npc_key).unwrap();
        e.doing = NpcDoing::Cast;
        e.active_cast = Some(jx2_world::ActiveCastState {
            skill_id: 42,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 64, y: 64 },
            release_frame: 10,
            total_frames: 20,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 2,
            chain_depth: 0,
        });
    }
    send_secondary(&mut world, &mut handler, 5002, 8, 99, 0, 0, 1, 6);
    assert_eq!(world.skill_effects().len(), 1);
    send_secondary(&mut world, &mut handler, 5002, 8, 42, 0, 0, 1, 7);
    assert_eq!(world.skill_effects().len(), 2);

    // cmd_state == 0x0a enters Hurt2 only from None and writes no 0x2_000a.
    world.get_mut(npc_key).unwrap().doing = NpcDoing::Stand;
    send_secondary(&mut world, &mut handler, 5002, 0x0a, 5, 0, 0, 1, 8);
    assert_eq!(world.get(npc_key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.entity_attr(npc_key, 0x2_000a), None);

    world.get_mut(npc_key).unwrap().doing = NpcDoing::None;
    send_secondary(&mut world, &mut handler, 5002, 0x0a, 5, 0, 0, 1, 9);
    assert_eq!(world.get(npc_key).unwrap().doing, NpcDoing::Hurt2);
    assert_eq!(world.entity_attr(npc_key, 0x2_000a), None);
}

#[test]
fn s2c_0x27_cmd10_to_cmd14_handlers_and_param3_cast() {
    let mut world = test_world();
    world.skills = test_skills_with_burst_res("cmd10_14");
    let mut handler = WorldSyncHandler::default();

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerNormalSync(Box::new(base_player_sync(1001))),
        1,
    );
    let local_key = world.local_player.expect("local player should spawn");

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(base_npc_sync(5003, 3))),
        2,
    );
    let target_key = world.get_by_dw_id(5003).expect("npc 5003 should exist");
    world
        .set_entity_mps_pos(target_key, jx2_world::WorldMpsCoord::new_2d(200, 300))
        .expect("set target mps");

    // 0x10 is an explicit no-op: leaves entity_flags unchanged and writes no 0x2_0010 attr.
    let flags_before = world.get(local_key).unwrap().entity_flags;
    send_secondary(&mut world, &mut handler, 1001, 0x10, 1, 1, 0, 1, 3);
    assert_eq!(world.get(local_key).unwrap().entity_flags, flags_before);
    assert_eq!(world.entity_attr(local_key, 0x2_0010), None);

    // 0x11 gates on param2 > 0, HasSkill (local_skills.base_level), and skill_type == 25.
    world.get_mut(local_key).unwrap().last_skill_id = 0;
    // Missing skill in local_skills -> ignored.
    send_secondary(&mut world, &mut handler, 1001, 0x11, 99, 1, 0, 1, 4);
    assert_eq!(world.get(local_key).unwrap().last_skill_id, 0);
    // Present skill but wrong skill_type (42 is type 1) -> ignored.
    world.local_skills.apply_learned_level(42, 1);
    send_secondary(&mut world, &mut handler, 1001, 0x11, 42, 1, 0, 1, 5);
    assert_eq!(world.get(local_key).unwrap().last_skill_id, 0);
    // Present skill, type 25, but param2 <= 0 -> ignored.
    world.local_skills.apply_learned_level(99, 1);
    send_secondary(&mut world, &mut handler, 1001, 0x11, 99, 0, 0, 1, 6);
    assert_eq!(world.get(local_key).unwrap().last_skill_id, 0);
    // Valid: param2 > 0, learned, type 25 -> records last_skill_id.
    send_secondary(&mut world, &mut handler, 1001, 0x11, 99, 1, 0, 1, 7);
    assert_eq!(world.get(local_key).unwrap().last_skill_id, 99);

    // 0x12 allocates cast seq and emits burst effect for a known skill.
    let effects_before = world.skill_effects().len();
    send_secondary(&mut world, &mut handler, 1001, 0x12, 42, 0, 0, 1, 8);
    assert_eq!(world.skill_effects().len(), effects_before + 1);

    // 0x13 clears active_cast and target_mps and enters RunAttackMagic.
    {
        let e = world.get_mut(local_key).unwrap();
        e.active_cast = Some(jx2_world::ActiveCastState {
            skill_id: 42,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 1, y: 2 },
            release_frame: 10,
            total_frames: 20,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
        e.target_mps = Some((10, 20));
    }
    send_secondary(&mut world, &mut handler, 1001, 0x13, 0, 0, 0, 1, 9);
    {
        let e = world.get(local_key).unwrap();
        assert_eq!(e.doing, NpcDoing::RunAttackMagic);
        assert_eq!(e.active_cast, None);
        assert_eq!(e.target_mps, None);
    }

    // 0x14 entity target (param1 == -1).
    let packed_param3 = ((5u32 << 16) | 42u32) as i32;
    send_secondary(
        &mut world,
        &mut handler,
        1001,
        0x14,
        -1,
        5003,
        packed_param3,
        1,
        10,
    );
    {
        let e = world.get(local_key).unwrap();
        assert_eq!(e.doing, NpcDoing::Attack);
        assert_eq!(e.last_skill_id, 42);
        assert_eq!(e.last_skill_level, 5);
        assert_eq!(e.last_attack_target, Some(WireAttackTarget::EntityId(5003)));
        let cast = e
            .active_cast
            .expect("active_cast set by 0x14 entity target");
        assert_eq!(cast.skill_id, 42);
        assert_eq!(cast.skill_level, 5);
        assert_eq!(cast.target, WireAttackTarget::EntityId(5003));
    }

    // 0x14 ground target (param1 != -1).
    world.get_mut(local_key).unwrap().doing = NpcDoing::Stand;
    let packed_ground = ((3u32 << 16) | 99u32) as i32;
    send_secondary(
        &mut world,
        &mut handler,
        1001,
        0x14,
        150,
        250,
        packed_ground,
        1,
        11,
    );
    {
        let e = world.get(local_key).unwrap();
        assert_eq!(e.doing, NpcDoing::Attack);
        assert_eq!(e.last_skill_id, 99);
        assert_eq!(e.last_skill_level, 3);
        assert_eq!(
            e.last_attack_target,
            Some(WireAttackTarget::GroundMps { x: 150, y: 250 })
        );
        let cast = e
            .active_cast
            .expect("active_cast set by 0x14 ground target");
        assert_eq!(cast.skill_id, 99);
        assert_eq!(cast.skill_level, 3);
        assert_eq!(cast.target, WireAttackTarget::GroundMps { x: 150, y: 250 });
    }

    for attr in 0x2_0010..=0x2_0014 {
        assert_eq!(world.entity_attr(local_key, attr), None);
    }
}

#[test]
fn s2c_0x58_binds_remote_counterpart_slot_gt_1_and_cleans_up_on_remove() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerNormalSync(Box::new(base_player_sync(1001))),
        1,
    );
    let local_key = world.get_by_dw_id(1001).expect("local player spawned");

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcPlayerSync(Box::new(S2cNpcPlayerSync {
            dw_id: 2001,
            field_05: 0,
            field_09: 0,
            mps_x: 64 * 32,
            mps_y: 64 * 32,
            reserved_15: [0; 16],
            has_extra: 1,
            extra_id: 1001,
            name: "ObserverOne".to_string(),
        })),
        2,
    );
    let k2001 = world.get_by_dw_id(2001).expect("remote player spawned");
    let e2001 = world.get(k2001).unwrap();
    assert_eq!(e2001.kind, NpcKind::Player);
    assert_eq!(e2001.name, "ObserverOne");
    assert_eq!(e2001.entity_flags & 0x202, 0x202);
    let cp2001 = match world.counterpart_for(k2001) {
        CounterpartLookup::Bound(cp) => cp,
        other => panic!("expected Bound remote counterpart, got {other:?}"),
    };
    assert!(cp2001.slot_index >= 2);
    assert_eq!(cp2001.dw_id, 2001);

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcPlayerSync(Box::new(S2cNpcPlayerSync {
            dw_id: 2002,
            field_05: 0,
            field_09: 0,
            mps_x: 64 * 32,
            mps_y: 64 * 32,
            reserved_15: [0; 16],
            has_extra: 0,
            extra_id: 1001,
            name: "IgnoredName".to_string(),
        })),
        3,
    );
    let k2002 = world.get_by_dw_id(2002).expect("second remote player");
    assert_eq!(world.get(k2002).unwrap().name, "");
    let cp2002 = match world.counterpart_for(k2002) {
        CounterpartLookup::Bound(cp) => cp,
        other => panic!("expected Bound remote counterpart, got {other:?}"),
    };
    assert!(cp2002.slot_index >= 2);
    assert_ne!(cp2002.slot_index, cp2001.slot_index);

    assert_eq!(
        can_see_concealed(&world, local_key, k2001),
        ConcealmentAccess::Unavailable {
            reason: "non-local target counterpart team roster unavailable",
        }
    );

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(Box::new(base_npc_sync(2003, 5))),
        4,
    );
    let k2003 = world.get_by_dw_id(2003).expect("ordinary player npc");
    assert_eq!(
        world.counterpart_for(k2003),
        CounterpartLookup::VerifiedAbsent
    );
    assert_eq!(
        can_see_concealed(&world, local_key, k2003),
        ConcealmentAccess::Hidden
    );

    // Existing remote player receiving 0x58 with has_extra == 0 keeps its existing name and slot.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcPlayerSync(Box::new(S2cNpcPlayerSync {
            dw_id: 2001,
            field_05: 0,
            field_09: 0,
            mps_x: 64 * 32,
            mps_y: 64 * 32,
            reserved_15: [0; 16],
            has_extra: 0,
            extra_id: 0,
            name: "ShouldNotOverwrite".to_string(),
        })),
        5,
    );
    assert_eq!(world.get(k2001).unwrap().name, "ObserverOne");
    assert_eq!(
        world.counterpart_for(k2001),
        CounterpartLookup::Bound(cp2001)
    );

    // Mutual exclusion: mark_counterpart_verified_absent does not overwrite a bound remote counterpart.
    world.mark_counterpart_verified_absent(k2001);
    assert_eq!(
        world.counterpart_for(k2001),
        CounterpartLookup::Bound(cp2001)
    );

    // Promote k2002 to local player via set_local_player: remote binding removed.
    assert!(world.set_local_player(k2002));
    assert_eq!(world.counterpart_for(k2002), CounterpartLookup::Unavailable);
    assert!(world.bind_local_player_counterpart(local_key, 1001));
    world.remove_entity(k2001);
    assert_eq!(world.counterpart_for(k2001), CounterpartLookup::Unavailable);

    // Re-bind a remote player and verify sync_world clears remote_counterparts.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcPlayerSync(Box::new(S2cNpcPlayerSync {
            dw_id: 2005,
            field_05: 0,
            field_09: 0,
            mps_x: 64 * 32,
            mps_y: 64 * 32,
            reserved_15: [0; 16],
            has_extra: 1,
            extra_id: 0,
            name: "ObserverTwo".to_string(),
        })),
        6,
    );
    let k2005 = world.get_by_dw_id(2005).expect("k2005 spawned");
    assert!(matches!(
        world.counterpart_for(k2005),
        CounterpartLookup::Bound(_)
    ));
    world.sync_world(1, RegionCoord::new(0, 0).region_id(), 0);
    assert_eq!(world.counterpart_for(k2005), CounterpartLookup::Unavailable);

    // bind_local_player_counterpart removes an active remote binding and subsequent 0x58 cannot downgrade it.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcPlayerSync(Box::new(S2cNpcPlayerSync {
            dw_id: 2006,
            field_05: 0,
            field_09: 0,
            mps_x: 64 * 32,
            mps_y: 64 * 32,
            reserved_15: [0; 16],
            has_extra: 0,
            extra_id: 0,
            name: String::new(),
        })),
        7,
    );
    let k2006 = world.get_by_dw_id(2006).expect("k2006 spawned");
    assert!(matches!(
        world.counterpart_for(k2006),
        CounterpartLookup::Bound(cp) if cp.slot_index >= 2
    ));
    assert!(world.bind_local_player_counterpart(k2006, 2006));
    assert!(matches!(
        world.counterpart_for(k2006),
        CounterpartLookup::Bound(cp) if cp.slot_index == 1
    ));
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcPlayerSync(Box::new(S2cNpcPlayerSync {
            dw_id: 2006,
            field_05: 0,
            field_09: 0,
            mps_x: 64 * 32,
            mps_y: 64 * 32,
            reserved_15: [0; 16],
            has_extra: 1,
            extra_id: 0,
            name: "NoDowngrade".to_string(),
        })),
        8,
    );
    assert!(matches!(
        world.counterpart_for(k2006),
        CounterpartLookup::Bound(cp) if cp.slot_index == 1
    ));
    assert_eq!(world.get(k2006).unwrap().name, "");
}
