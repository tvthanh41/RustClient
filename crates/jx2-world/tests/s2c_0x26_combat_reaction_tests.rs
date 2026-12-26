//! Regression and seam tests for `TASK-22-84`:
//! `S2C 0x26`/`0x24` stationary combat reactions (`5` Hurt, `6` Block, `7` Dodge)
//! and clearing stale local `Jump` targets on `0x25` hard snaps.

use std::path::Path;
use std::sync::Arc;

use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync, S2cNpcNormalSync,
    S2cNpcPosMinSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::coords::{mps_to_map, WorldMpsCoord};
use jx2_render::{IsometricCamera, LogicalAction, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    NpcCommand, NpcDoing, NpcTableParser, NpcTemplateTable, VisualRequestKey, WorldSimulation,
    WorldState, WorldSyncHandler, DEFAULT_UNLINKED_ACTION_FRAMES, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;

fn synthetic_npcs_table() -> NpcTemplateTable {
    // 0-based columns:
    // 0:Name 1:Kind 2:SeriesDef 3:SeriesAtk 4:Life 5:WalkSpeed 6:Hurt 7:Dodge 8:Block 9:Unused 10:NpcResType 11:ReplaceRes
    // Row 1 (`STR_G_MAN_STD`) is skipped for template_id numbering (`1..=N`) but captured into player_reaction_budgets[0].
    // Asymmetric NPC row (`template_id = 4`): Hurt=20, Dodge=5, Block=10 -> command order 5/6/7 = 20/10/5.
    let tsv = concat!(
        "Name\tKind\tSeriesDef\tSeriesAtk\tLife\tWalkSpeed\tHurt\tDodge\tBlock\tUnused\tNpcResType\tReplaceRes\n",
        "STR_G_MAN_STD\t5\t0\t0\t100\t8\t17\t8\t8\t0\tstd_man\t\n",
        "STR_G_MAN_STRONG\t5\t0\t0\t100\t8\t17\t8\t8\t0\tstrong_man\t\n",
        "STR_G_WOMAN_SEXY\t5\t0\t0\t100\t8\t17\t8\t8\t0\tsexy_woman\t\n",
        "STR_G_WOMAN_AMORETTO\t5\t0\t0\t100\t8\t17\t8\t8\t0\tamoretto_woman\t\n",
        "AsymMob\t4\t0\t0\t500\t6\t20\t5\t10\t0\tmob_res\t\n",
    );
    let mut table = NpcTableParser::parse(tsv.as_bytes()).expect("parse synthetic npcs.txt");
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    table
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn local_player_sync_packet(player_id: u32, mps: (i32, i32), figure: u8) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: 1,
        figure,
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
        mana: 500,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: mps.0,
        map_y: mps.1,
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
    }))
}

fn npc_normal_packet(
    id: u32,
    setting_idx: u32,
    kind_and_series: (u8, u8),
    mps: (i32, i32),
    state_byte: u8,
    command_params: [i32; 5],
) -> ServerPacket {
    let (kind, series) = kind_and_series;
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent: 100,
            dir: 8,
            flag_bit30: false,
        },
        npc_setting_idx: setting_idx,
        kind,
        series: series as i8,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte,
        stats_3d_41: [0; 5],
        camp: 1,
        command_params,
        aux_flags_57_5d: [0; 7],
        linked_npc_ids: [0; 5],
        master_id: 0,
        tong_banner_raw: 0,
        tong_name_id: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        mount_aura_byte_c3: 0,
        mount_aura_flag_c4: 0,
        mount_aura_word_c5: 0,
        aux_c7: 0,
        secondary_name: String::new(),
        stall_name: String::new(),
        title: String::new(),
        name: format!("Npc{id}"),
    }))
}

fn cmd_packet(npc_id: u32, cmd_kind: u8, param_x: i32, param_y: i32) -> ServerPacket {
    ServerPacket::NpcCommandSync(S2cNpcCommandSync {
        npc_id,
        cmd_kind: NpcCommandKind::from(cmd_kind),
        param_x,
        param_y,
        param_z: 0,
        extra: 0,
        skill_params: None,
    })
}

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_packet(sim: &mut WorldSimulation, packet: &ServerPacket) -> bool {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder
        .encode_s2c(packet)
        .expect("S2C packet encodes")
        .to_vec();
    sim.feed_network_frame(&bytes)
}

#[test]
fn ordinary_reactions_stay_stationary() {
    let table = synthetic_npcs_table();
    // Verify template_id numbering preserved (row 1 STR_G_MAN_STD skipped, AsymMob is template_id 4).
    let asym = table.get(4).expect("AsymMob at template_id 4");
    assert_eq!(asym.name, "AsymMob");
    assert_eq!(
        (asym.hurt_frames, asym.dodge_frames, asym.block_frames),
        (20, 5, 10)
    );

    let mut world = WorldState::new(table);
    let mut handler = WorldSyncHandler::new();
    handler.handle_packet(&mut world, &sync_world_packet(1, RegionCoord::new(0, 0)), 1);
    handler.handle_packet(
        &mut world,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (160, 160), 0),
        2,
    );
    let local_key = world.get_by_dw_id(LOCAL_PLAYER_ID).unwrap();

    // Local player: cmd 5 (Hurt, Y=50 => (17*150)/100 = 25), cmd 6 (Block => 8), cmd 7 (Dodge => 8).
    handler.handle_packet(&mut world, &cmd_packet(LOCAL_PLAYER_ID, 5, 999, 50), 3);
    {
        let e = world.get(local_key).unwrap();
        assert_eq!(e.doing, NpcDoing::Hurt);
        assert_eq!(e.target_mps, None);
        assert_eq!(e.total_frames, 25);
        assert_eq!(
            e.duration_fallbacks, 0,
            "template budget must not trigger fallback"
        );
        assert!(e.doing.blocks_client_move());
    }
    // Voluntary Walk is blocked while Hurt is active.
    assert!(!world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: 240,
                target_mps_y: 160,
            },
        )
        .unwrap());
    // Block/Dodge are rejected while Hurt is active.
    handler.handle_packet(&mut world, &cmd_packet(LOCAL_PLAYER_ID, 6, 0, 0), 4);
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Hurt);
    handler.handle_packet(&mut world, &cmd_packet(LOCAL_PLAYER_ID, 7, 0, 0), 5);
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Hurt);

    // Step 25 ticks: stationary throughout, returns to Stand on tick 25.
    for tick in 1..=25 {
        world.step_entity_fsm(local_key).unwrap();
        let e = world.get(local_key).unwrap();
        assert_eq!((e.mps_pos().x, e.mps_pos().y), (160, 160));
        if tick < 25 {
            assert_eq!(e.doing, NpcDoing::Hurt);
        } else {
            assert_eq!(e.doing, NpcDoing::Stand);
        }
    }

    // Negative scaling clamps Hurt to 1 frame.
    handler.handle_packet(&mut world, &cmd_packet(LOCAL_PLAYER_ID, 5, 0, -200), 30);
    assert_eq!(world.get(local_key).unwrap().total_frames, 1);
    world.step_entity_fsm(local_key).unwrap();
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Stand);

    // From Stand: cmd 6 enters Block (8 frames, stationary, voluntary Walk allowed immediately).
    handler.handle_packet(&mut world, &cmd_packet(LOCAL_PLAYER_ID, 6, 500, 600), 31);
    {
        let e = world.get(local_key).unwrap();
        assert_eq!(e.doing, NpcDoing::Block);
        assert_eq!(e.target_mps, None);
        assert_eq!(e.total_frames, 8);
        assert!(!e.doing.blocks_client_move());
    }
    // Voluntary Walk interrupts Block immediately.
    assert!(world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: 240,
                target_mps_y: 160,
            },
        )
        .unwrap());
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Walk);

    // While Walking, incoming cmd 6 (Block) and cmd 7 (Dodge) are rejected, while cmd 5 (Hurt) interrupts.
    handler.handle_packet(&mut world, &cmd_packet(LOCAL_PLAYER_ID, 6, 0, 0), 32);
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Walk);
    handler.handle_packet(&mut world, &cmd_packet(LOCAL_PLAYER_ID, 7, 0, 0), 33);
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Walk);
    handler.handle_packet(&mut world, &cmd_packet(LOCAL_PLAYER_ID, 5, 0, 0), 34);
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Hurt);
    assert_eq!(world.get(local_key).unwrap().target_mps, None);
    for _ in 0..17 {
        world.step_entity_fsm(local_key).unwrap();
    }
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Stand);

    // From Stand: cmd 7 enters Dodge (8 frames, stationary, recovers to Stand on tick 8).
    handler.handle_packet(&mut world, &cmd_packet(LOCAL_PLAYER_ID, 7, 0, 0), 55);
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Dodge);
    assert_eq!(world.get(local_key).unwrap().total_frames, 8);
    for tick in 1..=8 {
        world.step_entity_fsm(local_key).unwrap();
        let e = world.get(local_key).unwrap();
        assert_eq!((e.mps_pos().x, e.mps_pos().y), (160, 160));
        if tick < 8 {
            assert_eq!(e.doing, NpcDoing::Dodge);
        } else {
            assert_eq!(e.doing, NpcDoing::Stand);
        }
    }

    // Remote NPC with asymmetric budgets (Hurt=20, Block=10, Dodge=5) proves col 7=Dodge / col 8=Block.
    let mob_id = 0x2002;
    handler.handle_packet(
        &mut world,
        &npc_normal_packet(mob_id, 4u32 << 16, (4, 0), (200, 200), 1, [0; 5]),
        60,
    );
    let mob_key = world.get_by_dw_id(mob_id).unwrap();
    handler.handle_packet(&mut world, &cmd_packet(mob_id, 6, 0, 0), 61);
    assert_eq!(world.get(mob_key).unwrap().doing, NpcDoing::Block);
    assert_eq!(world.get(mob_key).unwrap().total_frames, 10);
    for _ in 0..10 {
        world.step_entity_fsm(mob_key).unwrap();
    }
    assert_eq!(world.get(mob_key).unwrap().doing, NpcDoing::Stand);

    handler.handle_packet(&mut world, &cmd_packet(mob_id, 7, 0, 0), 72);
    assert_eq!(world.get(mob_key).unwrap().doing, NpcDoing::Dodge);
    assert_eq!(world.get(mob_key).unwrap().total_frames, 5);
    for _ in 0..5 {
        world.step_entity_fsm(mob_key).unwrap();
    }
    assert_eq!(world.get(mob_key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(
        (
            world.get(mob_key).unwrap().mps_pos().x,
            world.get(mob_key).unwrap().mps_pos().y
        ),
        (200, 200)
    );

    // Fallback path: entity with no template in an empty table uses DEFAULT_UNLINKED_ACTION_FRAMES (18)
    // and increments duration_fallbacks (distinguishing template vs fallback).
    let mut empty_world = WorldState::new(NpcTemplateTable::empty());
    let mut empty_handler = WorldSyncHandler::new();
    empty_handler.handle_packet(
        &mut empty_world,
        &sync_world_packet(1, RegionCoord::new(0, 0)),
        1,
    );
    empty_handler.handle_packet(
        &mut empty_world,
        &npc_normal_packet(0x3001, 99u32 << 16, (4, 0), (128, 128), 1, [0; 5]),
        2,
    );
    let fallback_key = empty_world.get_by_dw_id(0x3001).unwrap();
    empty_handler.handle_packet(&mut empty_world, &cmd_packet(0x3001, 7, 0, 0), 3);
    let fb = empty_world.get(fallback_key).unwrap();
    assert_eq!(fb.doing, NpcDoing::Dodge);
    assert_eq!(fb.total_frames, u32::from(DEFAULT_UNLINKED_ACTION_FRAMES));
    assert_eq!(fb.duration_fallbacks, 1);
}

#[test]
fn initial_and_live_reactions_share_timing() {
    let mut world = WorldState::new(synthetic_npcs_table());
    let mut handler = WorldSyncHandler::new();
    handler.handle_packet(&mut world, &sync_world_packet(1, RegionCoord::new(0, 0)), 1);

    // state_byte 2 -> cmd 5 (Hurt), 3 -> cmd 6 (Block), 4 -> cmd 7 (Dodge).
    let cases = [
        (0x4001u32, 2u8, 5u8, 50i32, NpcDoing::Hurt, 30u32), // (20 * 150) / 100 = 30
        (0x4002u32, 3u8, 6u8, 0i32, NpcDoing::Block, 10u32),
        (0x4003u32, 4u8, 7u8, 0i32, NpcDoing::Dodge, 5u32),
    ];

    for (id, state_byte, cmd_id, param_y, expected_doing, expected_frames) in cases {
        let initial_id = id;
        let live_id = id + 0x100;

        // Initial 0x24 spawn in reaction state.
        handler.handle_packet(
            &mut world,
            &npc_normal_packet(
                initial_id,
                4u32 << 16,
                (4, 0),
                (160, 160),
                state_byte,
                [0, param_y, 0, 0, 0],
            ),
            10,
        );
        let initial_key = world.get_by_dw_id(initial_id).unwrap();

        // Live 0x26 reaction from Stand.
        handler.handle_packet(
            &mut world,
            &npc_normal_packet(live_id, 4u32 << 16, (4, 0), (160, 160), 1, [0; 5]),
            11,
        );
        handler.handle_packet(&mut world, &cmd_packet(live_id, cmd_id, 0, param_y), 12);
        let live_key = world.get_by_dw_id(live_id).unwrap();

        let e_init = world.get(initial_key).unwrap();
        let e_live = world.get(live_key).unwrap();
        assert_eq!(e_init.doing, expected_doing);
        assert_eq!(e_live.doing, expected_doing);
        assert_eq!(e_init.total_frames, expected_frames);
        assert_eq!(e_live.total_frames, expected_frames);
        assert_eq!(e_init.target_mps, None);
        assert_eq!(e_live.target_mps, None);
    }

    // Player with template_id == 0 and out-of-range figure falls back to populated player row (17/8/8).
    handler.handle_packet(
        &mut world,
        &npc_normal_packet(0x4500, 0, (5, 9), (192, 192), 3, [0; 5]),
        20,
    );
    let player_key = world.get_by_dw_id(0x4500).unwrap();
    assert_eq!(world.get(player_key).unwrap().doing, NpcDoing::Block);
    assert_eq!(world.get(player_key).unwrap().total_frames, 8);
}

#[test]
fn reaction_clips_reach_render_snapshot() {
    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation loads from real PAKs");

    assert!(feed_packet(&mut sim, &sync_world_packet(1, ACTIVE_CENTER)));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS, 0)
    ));

    let local_key = sim.world.get_by_dw_id(LOCAL_PLAYER_ID).unwrap();
    // Verify real npcs.txt loaded all 4 player body-type rows (17/8/8).
    for figure in 0..4u8 {
        sim.world.get_mut(local_key).unwrap().figure = figure;
        let entity = sim.world.get(local_key).unwrap();
        assert_eq!(
            sim.world.templates.reaction_budgets_for(entity),
            Some((17, 8, 8)),
            "real npcs.txt must populate player reaction budgets for figure {figure}"
        );
    }
    sim.world.get_mut(local_key).unwrap().figure = 0;

    let mut camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 640, 480);
    camera.set_zoom(5500);

    let extract_action = |key: &VisualRequestKey| match key {
        VisualRequestKey::Player { action, .. } | VisualRequestKey::NormalNpc { action, .. } => {
            *action
        }
    };
    let extract_clip = |model: &jx2_world::EntityVisualModel| match model {
        jx2_world::EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => paperdoll
            .body
            .as_ref()
            .and_then(|m| m.active_clip.as_deref())
            .map(str::to_string),
        jx2_world::EntityVisualModel::NormalNpc { model, .. } => model.active_clip.clone(),
    };

    // Capture the baseline Stand clip so each reaction proves it switches away from Stand.
    let _ = sim.render_snapshot(&camera, 40.0);
    let stand_visual = sim
        .render_bridge
        .get_visual(local_key)
        .expect("local player stand visual assembled");
    assert_eq!(
        extract_action(&stand_visual.request_key),
        LogicalAction::NormalStand
    );
    let stand_clip = extract_clip(&stand_visual.model).expect("stand active clip populated");
    assert!(!stand_clip.is_empty(), "stand clip must be non-empty");

    // Verify Hurt (cmd 5), Block (cmd 6), and Dodge (cmd 7) each reach render_snapshot with a real clip.
    for (cmd_id, expected_doing, expected_action, expected_frames) in [
        (5u8, NpcDoing::Hurt, LogicalAction::Hurt, 17u32),
        (6u8, NpcDoing::Block, LogicalAction::Block, 8u32),
        (7u8, NpcDoing::Dodge, LogicalAction::Dodge, 8u32),
    ] {
        // Return to Stand before each reaction so Block/Dodge are accepted.
        sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Stand;
        sim.world.get_mut(local_key).unwrap().cur_frame = 0;
        sim.world.get_mut(local_key).unwrap().total_frames = 0;

        assert!(feed_packet(
            &mut sim,
            &cmd_packet(LOCAL_PLAYER_ID, cmd_id, 0, 0)
        ));
        let e = sim.world.get(local_key).unwrap();
        assert_eq!(e.doing, expected_doing);
        assert_eq!(e.total_frames, expected_frames);

        let frame = sim.render_snapshot(&camera, 40.0);
        assert!(
            frame
                .scene
                .items()
                .iter()
                .any(|item| item.entity_id == u64::from(LOCAL_PLAYER_ID)),
            "local player must appear in render_snapshot during {expected_doing:?}"
        );
        let visual = sim
            .render_bridge
            .get_visual(local_key)
            .expect("local player visual assembled");
        assert_eq!(
            extract_action(&visual.request_key),
            expected_action,
            "visual.request_key must carry {expected_action:?} during {expected_doing:?}"
        );
        let active_clip = extract_clip(&visual.model);
        assert!(
            active_clip.as_deref().is_some_and(|c| !c.is_empty()),
            "expected non-empty active clip during {expected_doing:?}"
        );
        assert_ne!(
            active_clip.as_deref(),
            Some(stand_clip.as_str()),
            "active clip during {expected_doing:?} must switch away from stand clip `{stand_clip}`"
        );
    }
}

#[test]
fn local_jump_unlocks_on_snap_or_landing() {
    let mut world = WorldState::new(synthetic_npcs_table());
    let mut handler = WorldSyncHandler::new();
    let start_mps = (640, 640);
    handler.handle_packet(&mut world, &sync_world_packet(1, RegionCoord::new(1, 0)), 1);
    handler.handle_packet(
        &mut world,
        &local_player_sync_packet(LOCAL_PLAYER_ID, start_mps, 0),
        2,
    );
    let local_key = world.get_by_dw_id(LOCAL_PLAYER_ID).unwrap();

    // Put local player into airborne Jump toward (0, 0).
    assert!(world
        .send_command(
            local_key,
            NpcCommand::Jump {
                target_mps_x: 0,
                target_mps_y: 0,
            },
        )
        .unwrap());
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Jump);
    assert_eq!(world.get(local_key).unwrap().target_mps, Some((0, 0)));

    // Voluntary Walk is locked while airborne.
    assert!(!world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: 700,
                target_mps_y: 640,
            },
        )
        .unwrap());

    // halt_walk_run must leave Jump untouched (game_session.rs:7100 contract).
    world.halt_walk_run(local_key);
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Jump);
    assert_eq!(world.get(local_key).unwrap().target_mps, Some((0, 0)));

    // Smooth drift (delta <= 400 without snap flags) must preserve airborne Jump and lockout.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: LOCAL_PLAYER_ID,
            position: PackedNpcPosition {
                mps_x: (start_mps.0 + 100) as u32,
                mps_y: start_mps.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 1 << 4,
            flags2: 0,
        }),
        3,
    );
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Jump);
    assert_eq!(world.get(local_key).unwrap().target_mps, Some((0, 0)));

    // Hard snap (delta > 400) clears Jump via halt_local_movement and unlocks voluntary Walk.
    let snap_mps = (start_mps.0 + 450, start_mps.1);
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: LOCAL_PLAYER_ID,
            position: PackedNpcPosition {
                mps_x: snap_mps.0 as u32,
                mps_y: snap_mps.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 1 << 4,
            flags2: 0,
        }),
        4,
    );
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(local_key).unwrap().target_mps, None);
    assert!(world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: snap_mps.0 + 64,
                target_mps_y: snap_mps.1,
            },
        )
        .unwrap());
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Walk);

    // Path B: natural Jump landing also returns to Stand and unlocks voluntary Walk.
    let landed_target = (snap_mps.0 + 40, snap_mps.1);
    world.halt_local_movement(local_key);
    assert!(world
        .send_command(
            local_key,
            NpcCommand::Jump {
                target_mps_x: landed_target.0,
                target_mps_y: landed_target.1,
            },
        )
        .unwrap());
    for _ in 0..10 {
        world.step_entity_fsm(local_key).unwrap();
        if world.get(local_key).unwrap().doing == NpcDoing::Stand {
            break;
        }
    }
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(world.get(local_key).unwrap().target_mps, None);
    assert!(world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: landed_target.0 + 64,
                target_mps_y: landed_target.1,
            },
        )
        .unwrap());
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::Walk);
}

#[test]
fn synthetic_cmd7_replay_vs_legacy_jump_model() {
    let origin = (43702i32, 98115i32);
    let origin_region = mps_to_map(WorldMpsCoord::new_2d(origin.0, origin.1)).region;

    // 1. Pre-fix legacy Jump { 0, 0 } model reproduces the observed 4/10/20/30-tick displacements.
    let mut legacy_world = WorldState::new(synthetic_npcs_table());
    let mut legacy_handler = WorldSyncHandler::new();
    legacy_handler.handle_packet(&mut legacy_world, &sync_world_packet(207, origin_region), 1);
    legacy_handler.handle_packet(
        &mut legacy_world,
        &local_player_sync_packet(LOCAL_PLAYER_ID, origin, 0),
        2,
    );
    let legacy_key = legacy_world.get_by_dw_id(LOCAL_PLAYER_ID).unwrap();
    legacy_world.get_mut(legacy_key).unwrap().jump_speed = 20;
    assert!(legacy_world
        .send_command(
            legacy_key,
            NpcCommand::Jump {
                target_mps_x: 0,
                target_mps_y: 0,
            },
        )
        .unwrap());

    let expected_legacy_deltas = [
        (4u32, (-31, -74)),
        (10, (-77, -185)),
        (20, (-153, -370)),
        (30, (-230, -555)),
    ];
    let mut stepped = 0u32;
    for (target_ticks, expected_delta) in expected_legacy_deltas {
        while stepped < target_ticks {
            legacy_world.step_entity_fsm(legacy_key).unwrap();
            stepped += 1;
        }
        let pos = legacy_world.get(legacy_key).unwrap().mps_pos();
        let delta = (pos.x - origin.0, pos.y - origin.1);
        assert_eq!(
            delta, expected_delta,
            "pre-fix Jump {{0, 0}} displacement at tick {target_ticks}"
        );
    }

    // 2. Post-fix S2C 0x26 cmd 7 (0, 0) stays completely stationary at (43702, 98115) with zero drift.
    let mut fixed_world = WorldState::new(synthetic_npcs_table());
    let mut fixed_handler = WorldSyncHandler::new();
    fixed_handler.handle_packet(&mut fixed_world, &sync_world_packet(207, origin_region), 1);
    fixed_handler.handle_packet(
        &mut fixed_world,
        &local_player_sync_packet(LOCAL_PLAYER_ID, origin, 0),
        2,
    );
    let fixed_key = fixed_world.get_by_dw_id(LOCAL_PLAYER_ID).unwrap();
    fixed_world.get_mut(fixed_key).unwrap().jump_speed = 20;

    fixed_handler.handle_packet(&mut fixed_world, &cmd_packet(LOCAL_PLAYER_ID, 7, 0, 0), 3);
    assert_eq!(fixed_world.get(fixed_key).unwrap().doing, NpcDoing::Dodge);
    assert_eq!(fixed_world.get(fixed_key).unwrap().target_mps, None);
    assert_eq!(fixed_world.get(fixed_key).unwrap().total_frames, 8);

    for tick in 1..=30u32 {
        fixed_world.step_entity_fsm(fixed_key).unwrap();
        let e = fixed_world.get(fixed_key).unwrap();
        assert_eq!(
            (e.mps_pos().x - origin.0, e.mps_pos().y - origin.1),
            (0, 0),
            "post-fix cmd 7 must have zero drift at tick {tick}"
        );
        if tick < 8 {
            assert_eq!(e.doing, NpcDoing::Dodge);
        } else {
            assert_eq!(e.doing, NpcDoing::Stand);
        }
    }
}
