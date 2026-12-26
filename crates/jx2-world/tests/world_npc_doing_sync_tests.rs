//! Seam tests for `0x24`/`0x25`/`0x6d`/`0x26` doing-state dispatch, alive-state guards, and frame budgets.

use jx2_protocol::npc::{
    NpcCommandKind, NpcMinFlags, PackedNpcPosition, S2cNpcCommandSync, S2cNpcMinSync,
    S2cNpcNormalSync, S2cNpcPosMinSync,
};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::LogicalAction;
use jx2_world::{
    FiveElementSeries, NpcDoing, NpcKind, NpcTemplate, NpcTemplateTable, RegionCoord,
    VisualClipMetadata, WorldState, WorldSyncHandler,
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

/// Encodes a typed packet to its wire frame, decodes it again through the dispatcher,
/// and applies it via `WorldSyncHandler::handle_packet`.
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

#[test]
fn npc_normal_initial_corpse_command_uses_zero_frame_budget() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    let packet = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: 700,
        position: PackedNpcPosition {
            mps_x: 64,
            mps_y: 64,
            life_percent: 0,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: (4 << 16) | 1,
        kind: 3,
        series: 0,
        state_byte: 6,
        camp: 5,
        name: "CorpseNpc".to_string(),
        ..Default::default()
    }));

    deliver(&mut world, &mut handler, packet.clone(), 0);

    let key = world.get_by_dw_id(700).expect("entity 700 should exist");
    let entity = world.get(key).expect("entity 700 should exist");
    assert_eq!(entity.initial_command_id, 9);
    assert_eq!(entity.doing, NpcDoing::Corpse);
    assert_eq!(entity.total_frames, 0);
    assert_eq!(entity.duration_fallbacks, 0);

    for _ in 0..5 {
        world
            .step_entity_fsm(key)
            .expect("step_entity_fsm should succeed");
    }
    let entity = world.get(key).expect("entity 700 should exist");
    assert_eq!(entity.doing, NpcDoing::Corpse);
    assert_eq!(entity.cur_frame, 0);

    world.prepare_action_durations(
        key,
        &[VisualClipMetadata {
            action: LogicalAction::Death,
            clip_name: "死亡01".to_string(),
            num_frames: 9,
            frame_interval_ms: 155.55556,
            total_duration_ms: 1400.0,
            speed_percent: 100,
        }],
    );

    deliver(&mut world, &mut handler, packet, 1);

    let entity = world.get(key).expect("entity 700 should exist");
    assert_eq!(entity.doing, NpcDoing::Corpse);
    assert_eq!(entity.total_frames, 0);
    assert_eq!(entity.duration_fallbacks, 0);
}

#[test]
fn pos_min_and_min_sync_enforce_alive_state_and_corpse_dir_guards() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    let spawn = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: 710,
        position: PackedNpcPosition {
            mps_x: 64,
            mps_y: 64,
            life_percent: 100,
            dir: 4,
            flag_bit30: false,
        },
        npc_setting_idx: (4 << 16) | 1,
        kind: 3,
        series: 0,
        state_byte: 1, // INITIAL_DOING_TABLE[1] == 2 -> NpcDoing::Stand
        camp: 5,
        name: "GuardNpc".to_string(),
        ..Default::default()
    }));
    deliver(&mut world, &mut handler, spawn, 0);

    let key = world.get_by_dw_id(710).expect("entity 710 should exist");
    {
        let entity = world.get(key).expect("entity 710 should exist");
        assert_eq!(entity.doing, NpcDoing::Stand);
        assert_eq!(entity.dir, 4);
    }

    let pos_min = |life_percent: u8, dir: u8, flags1: u16| {
        ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: 710,
            position: PackedNpcPosition {
                mps_x: 64,
                mps_y: 64,
                life_percent,
                dir,
                flag_bit30: false,
            },
            flags1,
            flags2: 0,
        })
    };
    let min_sync = |life_percent: u8, dir: u8, bit15: bool| {
        ServerPacket::NpcMinSync(S2cNpcMinSync {
            id: 710,
            life_percent,
            dir,
            flags: NpcMinFlags {
                bit15,
                ..Default::default()
            },
        })
    };
    let cmd_sync = |cmd_kind: NpcCommandKind| {
        ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 710,
            cmd_kind,
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        })
    };

    // 1. Alive entity (NpcDoing::Stand):
    let before = handler.stats.unhandled_subcommands;
    deliver(&mut world, &mut handler, pos_min(92, 12, 1 << 4), 1);
    assert_eq!(handler.stats.unhandled_subcommands, before);
    assert_eq!(world.get(key).unwrap().dir, 12);
    assert_eq!(world.get(key).unwrap().life_percent, 92);

    deliver(&mut world, &mut handler, pos_min(85, 18, 0), 2);
    assert_eq!(handler.stats.unhandled_subcommands, before);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Death);
    world.get_mut(key).unwrap().doing = NpcDoing::Stand;

    let before = handler.stats.unhandled_subcommands;
    deliver(&mut world, &mut handler, min_sync(80, 20, true), 3);
    assert_eq!(handler.stats.unhandled_subcommands, before);
    assert_eq!(world.get(key).unwrap().dir, 20);
    assert_eq!(world.get(key).unwrap().life_percent, 80);

    deliver(&mut world, &mut handler, min_sync(75, 24, false), 4);
    assert_eq!(handler.stats.unhandled_subcommands, before + 1);

    // 2. Dead entity (NpcDoing::Death, entered via 0x26 NpcCommandKind::Death):
    deliver(&mut world, &mut handler, cmd_sync(NpcCommandKind::Death), 5);
    let dead_dir = {
        let entity = world.get(key).unwrap();
        assert_eq!(entity.doing, NpcDoing::Death);
        entity.dir
    };

    let before = handler.stats.unhandled_subcommands;
    deliver(&mut world, &mut handler, pos_min(10, 30, 0), 6);
    assert_eq!(handler.stats.unhandled_subcommands, before);
    assert_eq!(world.get(key).unwrap().dir, dead_dir);
    assert_eq!(world.get(key).unwrap().life_percent, 10);

    deliver(&mut world, &mut handler, pos_min(9, 34, 1 << 4), 7);
    assert_eq!(handler.stats.unhandled_subcommands, before);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Corpse);
    assert_eq!(world.get(key).unwrap().dir, dead_dir);
    world.get_mut(key).unwrap().doing = NpcDoing::Death;

    let before = handler.stats.unhandled_subcommands;
    deliver(&mut world, &mut handler, min_sync(8, 38, false), 8);
    assert_eq!(handler.stats.unhandled_subcommands, before);
    assert_eq!(world.get(key).unwrap().dir, dead_dir);
    assert_eq!(world.get(key).unwrap().life_percent, 8);

    deliver(&mut world, &mut handler, min_sync(7, 42, true), 9);
    assert_eq!(handler.stats.unhandled_subcommands, before + 1);
    assert_eq!(world.get(key).unwrap().dir, dead_dir);

    // 3. Corpse entity (NpcDoing::Corpse, entered via 0x26 NpcCommandKind::Corpse from Death):
    deliver(
        &mut world,
        &mut handler,
        cmd_sync(NpcCommandKind::Corpse),
        10,
    );
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Corpse);

    let before = handler.stats.unhandled_subcommands;
    deliver(&mut world, &mut handler, pos_min(3, 46, 0), 11);
    assert_eq!(handler.stats.unhandled_subcommands, before);
    assert_eq!(world.get(key).unwrap().dir, dead_dir);
    assert_eq!(world.get(key).unwrap().life_percent, 3);

    deliver(&mut world, &mut handler, pos_min(2, 50, 1 << 4), 12);
    assert_eq!(handler.stats.unhandled_subcommands, before);
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Corpse);
    assert_eq!(world.get(key).unwrap().dir, dead_dir);

    let before = handler.stats.unhandled_subcommands;
    deliver(&mut world, &mut handler, min_sync(1, 54, false), 13);
    assert_eq!(handler.stats.unhandled_subcommands, before);
    assert_eq!(world.get(key).unwrap().dir, dead_dir);
    assert_eq!(world.get(key).unwrap().life_percent, 1);

    deliver(&mut world, &mut handler, min_sync(0, 58, true), 14);
    assert_eq!(handler.stats.unhandled_subcommands, before + 1);
    assert_eq!(world.get(key).unwrap().dir, dead_dir);
}

#[test]
fn command_sync_dispatches_death_corpse_gate_and_full_width_hurt() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    let spawn = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: 720,
        position: PackedNpcPosition {
            mps_x: 64,
            mps_y: 64,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: (4 << 16) | 1,
        kind: 3,
        series: 0,
        state_byte: 8, // INITIAL_DOING_TABLE[8] == 0 -> keeps default Stand with 0 duration_fallbacks
        camp: 5,
        name: "CmdNpc".to_string(),
        ..Default::default()
    }));
    deliver(&mut world, &mut handler, spawn, 0);

    let key = world.get_by_dw_id(720).expect("entity 720 should exist");
    assert_eq!(world.get(key).unwrap().duration_fallbacks, 0);
    let cmd_sync = |cmd_kind: NpcCommandKind, param_y: i32| {
        ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 720,
            cmd_kind,
            param_x: 0,
            param_y,
            param_z: 0,
            extra: 0,
            skill_params: None,
        })
    };

    // 1. Hurt (0x0a) preserves full-width 32-bit param_y (> u16::MAX) without fallback.
    deliver(
        &mut world,
        &mut handler,
        cmd_sync(NpcCommandKind::Hurt, 70_000),
        1,
    );
    {
        let entity = world.get(key).unwrap();
        assert_eq!(entity.doing, NpcDoing::Hurt);
        assert_eq!(entity.total_frames, 70_000);
        assert_eq!(entity.duration_fallbacks, 0);
    }

    // 2. Death (0x08) sets NpcDoing::Death with 0x36 frames.
    deliver(
        &mut world,
        &mut handler,
        cmd_sync(NpcCommandKind::Death, 0),
        2,
    );
    {
        let entity = world.get(key).unwrap();
        assert_eq!(entity.doing, NpcDoing::Death);
        assert_eq!(entity.total_frames, 0x36);
    }

    // 3. Hurt (0x0a) is rejected while in Death.
    deliver(
        &mut world,
        &mut handler,
        cmd_sync(NpcCommandKind::Hurt, 12),
        3,
    );
    {
        let entity = world.get(key).unwrap();
        assert_eq!(entity.doing, NpcDoing::Death);
        assert_eq!(entity.total_frames, 0x36);
    }

    // 4. Corpse (0x09) is accepted from Death with 0-frame budget and no fallback.
    deliver(
        &mut world,
        &mut handler,
        cmd_sync(NpcCommandKind::Corpse, 0),
        4,
    );
    {
        let entity = world.get(key).unwrap();
        assert_eq!(entity.doing, NpcDoing::Corpse);
        assert_eq!(entity.total_frames, 0);
        assert_eq!(entity.duration_fallbacks, 0);
    }

    // 5. Death (0x08) and Knockdown (0x0b) are both rejected while in Corpse.
    deliver(
        &mut world,
        &mut handler,
        cmd_sync(NpcCommandKind::Death, 0),
        5,
    );
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Corpse);

    deliver(
        &mut world,
        &mut handler,
        cmd_sync(NpcCommandKind::Knockdown, 0),
        6,
    );
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Corpse);
}

#[test]
fn non_duration_none_and_stand_commands_use_zero_frame_budget() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    let normal_stand_clip = [VisualClipMetadata {
        action: LogicalAction::NormalStand,
        clip_name: "站立01".to_string(),
        num_frames: 9,
        frame_interval_ms: 155.55556,
        total_duration_ms: 1400.0,
        speed_percent: 100,
    }];

    // 1. `0x24` `INITIAL_DOING_TABLE` reachable `None`/`Stand` state bytes:
    //    0 -> 0x01 (`None`), 1 -> 0x02 (`Stand`), 12 -> 0x0c (`None`), 18 -> 0x10 (`None`).
    for (idx, (state_byte, expected_cmd, expected_doing)) in [
        (0u8, 0x01u8, NpcDoing::None),
        (1, 0x02, NpcDoing::Stand),
        (12, 0x0c, NpcDoing::None),
        (18, 0x10, NpcDoing::None),
    ]
    .into_iter()
    .enumerate()
    {
        let dw_id = 730 + idx as u32;
        let spawn = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: dw_id,
            position: PackedNpcPosition {
                mps_x: 64,
                mps_y: 64,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: (4 << 16) | 1,
            kind: 3,
            series: 0,
            state_byte,
            camp: 5,
            name: format!("StandInit{state_byte}"),
            ..Default::default()
        }));

        deliver(&mut world, &mut handler, spawn.clone(), 0);
        let key = world.get_by_dw_id(dw_id).expect("entity should spawn");
        let entity = world.get(key).unwrap();
        assert_eq!(entity.initial_command_id, expected_cmd);
        assert_eq!(entity.doing, expected_doing);
        assert_eq!(entity.total_frames, 0);
        assert_eq!(entity.duration_fallbacks, 0);

        // Even with prepared NormalStand clip metadata, duplicate 0x24 stays 0-budget.
        world.prepare_action_durations(key, &normal_stand_clip);
        deliver(&mut world, &mut handler, spawn, 1);
        let entity = world.get(key).unwrap();
        assert_eq!(entity.doing, expected_doing);
        assert_eq!(entity.total_frames, 0);
        assert_eq!(entity.duration_fallbacks, 0);
    }

    // 2. `0x26` non-duration `None`/`Stand` commands:
    //    `0x0c`, `0x0d`, `0x10`, `0x1c` -> `NpcDoing::None`; `0x12`, `0x18` -> `NpcDoing::Stand`.
    let spawn = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: 740,
        position: PackedNpcPosition {
            mps_x: 64,
            mps_y: 64,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: (4 << 16) | 1,
        kind: 3,
        series: 0,
        state_byte: 1,
        camp: 5,
        name: "StandCmdNpc".to_string(),
        ..Default::default()
    }));
    deliver(&mut world, &mut handler, spawn, 0);
    let key = world.get_by_dw_id(740).expect("entity 740 should exist");

    let cases = [
        (0x0cu8, NpcDoing::None),
        (0x0d, NpcDoing::None),
        (0x10, NpcDoing::None),
        (0x1c, NpcDoing::None),
        (0x12, NpcDoing::Stand),
        (0x18, NpcDoing::Stand),
    ];

    for (tick_offset, (cmd_byte, expected_doing)) in cases.iter().enumerate() {
        let cmd = ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 740,
            cmd_kind: NpcCommandKind::from(*cmd_byte),
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        });
        deliver(&mut world, &mut handler, cmd, 10 + tick_offset as u64);
        let entity = world.get(key).unwrap();
        assert_eq!(entity.doing, *expected_doing, "cmd 0x{cmd_byte:02x}");
        assert_eq!(entity.total_frames, 0, "cmd 0x{cmd_byte:02x}");
        assert_eq!(entity.duration_fallbacks, 0, "cmd 0x{cmd_byte:02x}");
    }

    // Also verify with prepared NormalStand metadata that 0x26 does not borrow visual clip frames.
    world.prepare_action_durations(key, &normal_stand_clip);
    for (tick_offset, (cmd_byte, expected_doing)) in cases.iter().enumerate() {
        let cmd = ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 740,
            cmd_kind: NpcCommandKind::from(*cmd_byte),
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        });
        deliver(&mut world, &mut handler, cmd, 30 + tick_offset as u64);
        let entity = world.get(key).unwrap();
        assert_eq!(entity.doing, *expected_doing, "cmd 0x{cmd_byte:02x}");
        assert_eq!(entity.total_frames, 0, "cmd 0x{cmd_byte:02x}");
        assert_eq!(entity.duration_fallbacks, 0, "cmd 0x{cmd_byte:02x}");
    }
}
