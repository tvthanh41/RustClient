//! Seam tests for 3-phase `Special1 -> Special2 -> Special3` leap trajectory (`TASK-22-62A`).

use jx2_nav::ObstacleGrid;
use jx2_protocol::npc::{NpcCommandKind, PackedNpcPosition, S2cNpcCommandSync, S2cNpcNormalSync};
use jx2_protocol::ServerPacket;
use jx2_render::coords::{MapCellCoord, RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};
use jx2_world::{
    compute_leap_trajectory, dir64_from_delta, FiveElementSeries, NpcCommand, NpcDoing, NpcKind,
    NpcTemplate, NpcTemplateTable, SkillTable, WorldState, WorldSyncHandler,
};

fn empty_region_cells() -> [[u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize] {
    [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize]
}

fn test_templates() -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    table.insert(NpcTemplate {
        template_id: 1,
        name: "LeapTester".to_string(),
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

fn leap_skill_table() -> SkillTable {
    let tsv = concat!(
        "ID\tType\tBurstTime\tBurstSpeed\tAnkyloseTime\tAnkyloseSpeed\tDefaultAttrib1\tDefaultValue1\n",
        "20\t7\t8\t30\t8\t20\tskill_cast_interval\t9\n",
        "140\t14\t8\t30\t8\t20\t\t\n",
    );
    SkillTable::parse(tsv.as_bytes())
}

fn setup_world_with_grid(
    cells_00: [[u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
) -> (WorldState, WorldSyncHandler, jx2_world::EntityKey) {
    let mut world = WorldState::new(test_templates());
    world.skills = leap_skill_table();
    let reg = RegionCoord::new(0, 0);
    world.sync_world(1, reg.region_id(), 0);

    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, cells_00);
    grid.insert_raw_region(RegionCoord::new(1, 0), empty_region_cells());
    world.set_obstacle_grid(Some(grid));

    let mut handler = WorldSyncHandler::new();
    let spawn = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: 5001,
        position: PackedNpcPosition {
            mps_x: 64,
            mps_y: 160,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: (1 << 16) | 1,
        kind: 5,
        series: 0,
        state_byte: 1,
        camp: 1,
        name: "RemoteLeaper".to_string(),
        ..Default::default()
    }));
    handler.handle_packet(&mut world, &spawn, 0);
    let key = world.get_by_dw_id(5001).expect("remote entity spawned");
    (world, handler, key)
}

#[test]
fn compute_leap_trajectory_partitions_short_long_and_rejects_nonpositive_speed() {
    // Skill 20: up_frames = 8, down_frames = 8, speed = 30 -> threshold = (8-5)*30 + (8-5)*30 = 180.
    let short = compute_leap_trajectory(20, 1, 7, (64, 160), (184, 160), (8, 8), 30)
        .expect("short leap must resolve");
    assert_eq!(short.mid_frames, 0);
    assert_eq!(short.up_frames, 7); // 120 / (2 * 30) + 5
    assert_eq!(short.down_frames, 7);
    assert_eq!(short.dir64, dir64_from_delta(120, 0));
    assert_eq!(short.speed, 30);
    assert_eq!(short.target_mps, (184, 160));

    let long = compute_leap_trajectory(20, 1, 7, (64, 160), (364, 160), (8, 8), 30)
        .expect("long leap must resolve");
    assert_eq!(long.up_frames, 8);
    assert_eq!(long.mid_frames, 5); // (300 - 180) / 30 + 1
    assert_eq!(long.down_frames, 8);
    assert_eq!(long.dir64, dir64_from_delta(300, 0));

    assert_eq!(
        compute_leap_trajectory(20, 1, 7, (64, 160), (364, 160), (8, 8), 0),
        None
    );
    assert_eq!(
        compute_leap_trajectory(20, 1, 7, (64, 160), (364, 160), (8, 8), -10),
        None
    );
}

#[test]
fn skill_20_advances_three_phases_across_jumpable_obstacle_and_lands() {
    let mut cells = empty_region_cells();
    // Jumpable barrier (`0x13` = full-cell `ObstacleKind::Jump`) along the leap path at cell_x = 6, cell_y = 5 (x = 192..224).
    cells[6][5] = 0x13;
    let (mut world, _handler, key) = setup_world_with_grid(cells);

    let accepted = world
        .send_command(
            key,
            NpcCommand::Leap {
                skill_id: 20,
                skill_level: 1,
                skill_type: 7,
                target_x: 364, // +300 MPS east -> up=8, mid=5, down=8
                target_y: 160,
                up_frames: 8,
                down_frames: 8,
                speed: 30,
            },
        )
        .expect("send_command succeeds");
    assert!(accepted);

    let initial = world.get(key).unwrap();
    assert_eq!(initial.doing, NpcDoing::Special1);
    assert_eq!(initial.total_frames, 8);
    assert_eq!(initial.dir, dir64_from_delta(300, 0));

    // Wind-up ticks 1..=4 stay stationary (`cur_frame < 5`).
    for _ in 0..4 {
        world.step_entity_fsm(key).unwrap();
        let e = world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Special1);
        assert_eq!(e.mps_pos().x, 64);
    }

    // Ticks 5..=7 advance 30 MPS/tick (+90 MPS total), then tick 8 transitions to Special2.
    for step_idx in 1..=3 {
        world.step_entity_fsm(key).unwrap();
        let e = world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Special1);
        assert_eq!(e.mps_pos().x, 64 + 30 * step_idx);
    }
    world.step_entity_fsm(key).unwrap();
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Special2);
    assert_eq!(world.get(key).unwrap().total_frames, 5);

    // Special2 advances 4 ticks (+120 MPS, crossing the jumpable cell at x=192..224), then tick 5 enters Special3.
    for step_idx in 1..=4 {
        world.step_entity_fsm(key).unwrap();
        let e = world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Special2);
        assert_eq!(e.mps_pos().x, 154 + 30 * step_idx);
    }
    world.step_entity_fsm(key).unwrap();
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Special3);
    assert_eq!(world.get(key).unwrap().total_frames, 8);

    // Special3 advances 3 ticks (`cur_frame <= 8 - 5`), holds 4 recovery ticks, and returns to Stand on tick 8.
    for step_idx in 1..=3 {
        world.step_entity_fsm(key).unwrap();
        let e = world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Special3);
        assert_eq!(e.mps_pos().x, 274 + 30 * step_idx);
    }
    let landed_x = world.get(key).unwrap().mps_pos().x;
    assert_eq!(landed_x, 364);
    for _ in 0..4 {
        world.step_entity_fsm(key).unwrap();
        let e = world.get(key).unwrap();
        assert_eq!(e.doing, NpcDoing::Special3);
        assert_eq!(e.mps_pos().x, landed_x);
    }
    world.step_entity_fsm(key).unwrap();
    let final_e = world.get(key).unwrap();
    assert_eq!(final_e.doing, NpcDoing::Stand);
    assert!(final_e.leap.is_none());
    assert_eq!(final_e.mps_pos().x, 364);
    assert_eq!(final_e.mps_pos().y, 160);
}

#[test]
fn leap_stops_early_on_solid_normal_wall() {
    let mut cells = empty_region_cells();
    // Solid Normal wall (`0x11` = full-cell `ObstacleKind::Normal`) at cell_x = 4, cell_y = 5 (x = 128..160).
    cells[4][5] = 0x11;
    let (mut world, _handler, key) = setup_world_with_grid(cells);

    assert!(world
        .send_command(
            key,
            NpcCommand::Leap {
                skill_id: 20,
                skill_level: 1,
                skill_type: 7,
                target_x: 364,
                target_y: 160,
                up_frames: 8,
                down_frames: 8,
                speed: 30,
            },
        )
        .unwrap());

    for _ in 0..40 {
        world.step_entity_fsm(key).unwrap();
        if world.get(key).unwrap().doing == NpcDoing::Stand {
            break;
        }
    }

    let final_e = world.get(key).unwrap();
    assert_eq!(final_e.doing, NpcDoing::Stand);
    assert!(final_e.leap.is_none());
    assert!(
        final_e.mps_pos().x > 64 && final_e.mps_pos().x < 128,
        "entity must advance toward wall then stop before solid wall at x=128, got {}",
        final_e.mps_pos().x
    );
}

#[test]
fn skill_type_14_teleports_on_special3_when_jumpable_and_skips_when_blocked() {
    // Case A: jumpable destination snaps on Special3 entry and holds through landing.
    let (mut world, _handler, key) = setup_world_with_grid(empty_region_cells());
    let target = (280, 224);
    assert!(world
        .send_command(
            key,
            NpcCommand::Leap {
                skill_id: 140,
                skill_level: 1,
                skill_type: 14,
                target_x: target.0,
                target_y: target.1,
                up_frames: 8,
                down_frames: 8,
                speed: 30,
            },
        )
        .unwrap());

    let mut entered_special3 = false;
    for _ in 0..40 {
        world.step_entity_fsm(key).unwrap();
        let e = world.get(key).unwrap();
        if e.doing == NpcDoing::Special3 {
            entered_special3 = true;
            assert_eq!((e.mps_pos().x, e.mps_pos().y), target);
        }
        if e.doing == NpcDoing::Stand {
            break;
        }
    }
    assert!(entered_special3, "skill_type 14 must enter Special3");
    let final_e = world.get(key).unwrap();
    assert_eq!(final_e.doing, NpcDoing::Stand);
    assert_eq!((final_e.mps_pos().x, final_e.mps_pos().y), target);

    // Case B: solid wall at target prevents Special3 teleport snap.
    let mut blocked_cells = empty_region_cells();
    let blocked_target = (280, 224); // cell_x = 8, cell_y = 7
    blocked_cells[8][7] = 0x11;
    let (mut blocked_world, _handler, blocked_key) = setup_world_with_grid(blocked_cells);
    assert!(blocked_world
        .send_command(
            blocked_key,
            NpcCommand::Leap {
                skill_id: 140,
                skill_level: 1,
                skill_type: 14,
                target_x: blocked_target.0,
                target_y: blocked_target.1,
                up_frames: 8,
                down_frames: 8,
                speed: 30,
            },
        )
        .unwrap());
    for _ in 0..40 {
        blocked_world.step_entity_fsm(blocked_key).unwrap();
        if blocked_world.get(blocked_key).unwrap().doing == NpcDoing::Stand {
            break;
        }
    }
    let blocked_pos = blocked_world.get(blocked_key).unwrap().mps_pos();
    assert_ne!((blocked_pos.x, blocked_pos.y), blocked_target);
}

#[test]
fn remote_skill_leaps_but_command_7_stays_put() {
    let (mut world, mut handler, key) = setup_world_with_grid(empty_region_cells());
    if let Some(e) = world.get_mut(key) {
        e.jump_speed = 24;
    }

    // 1. S2C 0x26 cmd_kind = 0x19 (Cast/Skill) with Skill 20 (skill_type == 7) routes to NpcCommand::Leap.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 5001,
            cmd_kind: NpcCommandKind::from(0x19),
            param_x: 304, // +240 MPS east
            param_y: 160,
            param_z: (1 << 16) | 20,
            extra: 0,
            skill_params: Some((10 << 16, 0)),
        }),
        1,
    );

    let after_sync = world.get(key).unwrap();
    assert_eq!(after_sync.doing, NpcDoing::Special1);
    assert!(after_sync.leap.is_some());
    assert!(after_sync.active_cast.is_some());

    let mut saw_special2 = false;
    let mut saw_special3 = false;
    for _ in 0..40 {
        world.step_entity_fsm(key).unwrap();
        match world.get(key).unwrap().doing {
            NpcDoing::Special2 => saw_special2 = true,
            NpcDoing::Special3 => saw_special3 = true,
            NpcDoing::Stand => break,
            _ => {}
        }
    }
    assert!(saw_special2 && saw_special3);
    let after_leap = world.get(key).unwrap().mps_pos();
    assert_eq!(after_leap.x, 304);
    assert_eq!(after_leap.y, 160);

    // 2. S2C 0x26 cmd_kind = 0x07 is stationary Dodge and must ignore (param_x, param_y) coordinates.
    let ignored_coords = (after_leap.x + 64, after_leap.y);
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 5001,
            cmd_kind: NpcCommandKind::Jump,
            param_x: ignored_coords.0,
            param_y: ignored_coords.1,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
        50,
    );

    let dodging = world.get(key).unwrap();
    assert_eq!(dodging.doing, NpcDoing::Dodge);
    assert_eq!(dodging.target_mps, None);
    assert_eq!((dodging.mps_pos().x, dodging.mps_pos().y), (304, 160));

    for _ in 0..10 {
        world.step_entity_fsm(key).unwrap();
        if world.get(key).unwrap().doing == NpcDoing::Stand {
            break;
        }
    }
    let after_dodge = world.get(key).unwrap();
    assert_eq!(after_dodge.doing, NpcDoing::Stand);
    assert_eq!(
        (after_dodge.mps_pos().x, after_dodge.mps_pos().y),
        (304, 160)
    );
    let expected_cell = MapCellCoord::new(RegionCoord::new(0, 0), 9, 5);
    assert_eq!(after_dodge.spatial.region, expected_cell.region);
}

#[test]
fn stale_leap_cleared_on_normal_sync_detached_reset_and_sync_world() {
    let (mut world, mut handler, key) = setup_world_with_grid(empty_region_cells());
    let leap_cmd = NpcCommand::Leap {
        skill_id: 140,
        skill_level: 1,
        skill_type: 14,
        target_x: 280,
        target_y: 224,
        up_frames: 8,
        down_frames: 8,
        speed: 30,
    };

    // 1. Existing mid-leap entity overwritten by S2cNpcNormalSync must clear `leap`.
    assert!(world.send_command(key, leap_cmd).unwrap());
    assert!(world.get(key).unwrap().leap.is_some());
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: 5001,
            position: PackedNpcPosition {
                mps_x: 64,
                mps_y: 160,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: (1 << 16) | 1,
            kind: 5,
            series: 0,
            state_byte: 1,
            camp: 1,
            name: "RemoteLeaper".to_string(),
            ..Default::default()
        })),
        2,
    );
    let after_normal = world.get(key).unwrap();
    assert_eq!(after_normal.doing, NpcDoing::Stand);
    assert!(after_normal.active_cast.is_none());
    assert!(after_normal.leap.is_none());

    // 2. Detached mid-leap entity hitting `reset_to_on_stand` (cmd 0x08 when region_slot is None) clears `leap`.
    assert!(world.send_command(key, leap_cmd).unwrap());
    world.get_mut(key).unwrap().region_slot = None;
    assert!(world.get(key).unwrap().leap.is_some());
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 5001,
            cmd_kind: NpcCommandKind::Death,
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
        3,
    );
    let after_detached = world.get(key).unwrap();
    assert_eq!(after_detached.doing, NpcDoing::None);
    assert!(after_detached.active_cast.is_none());
    assert!(after_detached.leap.is_none());

    // 3. Local player mid-leap transitioning maps via `sync_world` clears `leap`.
    world.local_player = Some(key);
    assert!(world.send_command(key, leap_cmd).unwrap());
    assert!(world.get(key).unwrap().leap.is_some());
    world.sync_world(2, RegionCoord::new(0, 0).region_id(), 0);
    let after_sync_world = world.get(key).unwrap();
    assert_eq!(after_sync_world.doing, NpcDoing::Stand);
    assert!(after_sync_world.active_cast.is_none());
    assert!(after_sync_world.leap.is_none());
}

#[test]
fn world_render_bridge_resolves_skill_20_special1_holds_special2_and_switches_special3() {
    use std::path::Path;
    use std::sync::Arc;

    use jx2_protocol::WireAttackTarget;
    use jx2_render::{IsometricCamera, LogicalAction};
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::{
        ActiveCastState, EntityVisualModel, NameColorPalette, OverheadDisplayOptions,
        VisualRequestKey, WorldRenderBridge, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
    };

    const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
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
    let vfs = Arc::new(vfs);

    let templates = NpcTemplateTable::from_vfs(&vfs).expect("npcs.txt must load");
    let mut world = WorldState::new(templates);
    world.skills = SkillTable::from_vfs(&vfs).expect("skills.txt and skill_res.txt must load");
    let center = RegionCoord::new(3, 3);
    let start_mps = (3 * 512 + 128, 3 * 1024 + 128);
    let target_mps = (start_mps.0 + 300, start_mps.1);
    world.recenter_region_window(center);

    let player_key = world
        .spawn_from_setting_idx(0x2001, (4u32 << 16) | 1, Some(start_mps))
        .expect("spawn player");
    {
        let player = world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.name = "KhinhCongTester".to_string();
        player.npc_res_type.clear();
        player.stature_offset = 0;
    }
    assert!(world.bind_local_player_counterpart(player_key, 0x2001));

    // Without active_cast, Special1..=Special3 keep their CritAttack fallback key (skill_id = 0).
    world.get_mut(player_key).unwrap().doing = NpcDoing::Special1;
    match VisualRequestKey::from_entity(world.get(player_key).unwrap(), &world.templates) {
        VisualRequestKey::Player {
            action,
            skill_id,
            cast_stage,
            cast_seq,
            ..
        } => {
            assert_eq!(action, LogicalAction::CritAttack);
            assert_eq!((skill_id, cast_stage, cast_seq), (0, 0, 0));
        }
        other => panic!("expected Player VisualRequestKey, got {other:?}"),
    }

    let mut bridge = WorldRenderBridge::new(vfs).expect("WorldRenderBridge::new must succeed");
    let camera = IsometricCamera::with_focus(start_mps.0, start_mps.1, 1280, 720);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    // Dispatch Skill 20 leap + attach active_cast.
    let (burst_time, ankylose_time, burst_speed) = {
        let row = world
            .skills
            .combat_row(20)
            .expect("Skill 20 combat row must exist");
        (row.burst_time, row.ankylose_time, row.burst_speed)
    };
    assert!(world
        .send_command(
            player_key,
            NpcCommand::Leap {
                skill_id: 20,
                skill_level: 1,
                skill_type: 7,
                target_x: target_mps.0,
                target_y: target_mps.1,
                up_frames: burst_time,
                down_frames: ankylose_time,
                speed: burst_speed,
            },
        )
        .expect("leap send_command succeeds"));
    {
        let player = world.get_mut(player_key).unwrap();
        let cast_seq = player.allocate_cast_seq();
        player.active_cast = Some(ActiveCastState {
            skill_id: 20,
            skill_level: 1,
            target: WireAttackTarget::GroundMps {
                x: target_mps.0,
                y: target_mps.1,
            },
            release_frame: burst_time.max(1) as u32,
            total_frames: (burst_time.max(1) + ankylose_time.max(0)) as u32,
            released: false,
            cooldown_delay_ticks: 9,
            cast_seq,
            chain_depth: 0,
        });
    }

    let body_clip_and_elapsed = |bridge: &WorldRenderBridge| -> (Option<String>, f32) {
        let vis = bridge
            .get_visual(player_key)
            .expect("player visual must be cached");
        match &vis.model {
            EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
                let body = paperdoll.body.as_ref().expect("player body must exist");
                (body.active_clip.clone(), body.elapsed_ms)
            }
            other => panic!("expected PlayerPaperdoll, got {other:?}"),
        }
    };

    let expected_burst_clip = world
        .skills
        .resource_entry(20)
        .expect("Skill 20 skill_res.txt entry must exist")
        .ani_burst_not_on_horse
        .clone();
    let expected_end_clip = world
        .skills
        .resource_entry(20)
        .expect("Skill 20 skill_res.txt entry must exist")
        .ani_end_not_on_horse
        .clone();
    assert_eq!(expected_burst_clip, "轻功-跃起");
    assert_eq!(expected_end_clip, "轻功-落地");

    // Stage 0 (Special1): resolves AniBurstSkillNotOnHorse ("轻功-跃起").
    assert_eq!(world.get(player_key).unwrap().doing, NpcDoing::Special1);
    bridge.advance_visuals(&world, 55.0);
    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let s1_key = bridge
        .get_visual(player_key)
        .expect("Special1 visual")
        .request_key
        .clone();
    assert!(
        matches!(
            s1_key,
            VisualRequestKey::Player {
                skill_id: 20,
                cast_stage: 0,
                cast_seq: 1,
                ..
            }
        ),
        "expected Special1 cast_stage=0 key, got {s1_key:?}"
    );
    let (s1_clip, s1_elapsed) = body_clip_and_elapsed(&bridge);
    assert_eq!(s1_clip.as_deref(), Some(expected_burst_clip.as_str()));
    assert!(s1_elapsed > 0.0, "Special1 clip must advance elapsed_ms");
    let loads_after_s1 = bridge.load_attempts_total();

    // Advance FSM until Special2: airborne hold must reuse Special1 clip without reloading or resetting elapsed_ms.
    while world.get(player_key).unwrap().doing == NpcDoing::Special1 {
        world.step_entity_fsm(player_key).unwrap();
    }
    assert_eq!(world.get(player_key).unwrap().doing, NpcDoing::Special2);
    bridge.advance_visuals(&world, 55.0);
    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let s2_key = bridge
        .get_visual(player_key)
        .expect("Special2 visual")
        .request_key
        .clone();
    assert_eq!(
        s2_key, s1_key,
        "Special2 must keep identical VisualRequestKey to avoid mid-air restart"
    );
    assert_eq!(
        bridge.load_attempts_total(),
        loads_after_s1,
        "Special2 must not trigger a visual reload"
    );
    let (s2_clip, s2_elapsed) = body_clip_and_elapsed(&bridge);
    assert_eq!(s2_clip.as_deref(), Some(expected_burst_clip.as_str()));
    assert!(
        s2_elapsed > s1_elapsed,
        "Special2 must continue playback without resetting elapsed_ms (s1={s1_elapsed}, s2={s2_elapsed})"
    );

    // Advance FSM until Special3: transitions to cast_stage=1 and resolves AniEndSkillNotOnHorse.
    while world.get(player_key).unwrap().doing == NpcDoing::Special2 {
        world.step_entity_fsm(player_key).unwrap();
    }
    assert_eq!(world.get(player_key).unwrap().doing, NpcDoing::Special3);
    bridge.advance_visuals(&world, 55.0);
    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let s3_key = bridge
        .get_visual(player_key)
        .expect("Special3 visual")
        .request_key
        .clone();
    assert!(
        matches!(
            s3_key,
            VisualRequestKey::Player {
                skill_id: 20,
                cast_stage: 1,
                cast_seq: 1,
                ..
            }
        ),
        "expected Special3 cast_stage=1 key, got {s3_key:?}"
    );
    assert_eq!(
        bridge.load_attempts_total(),
        loads_after_s1,
        "Special3 must switch to stage 1 landing clip via player fast path without full rebuild"
    );
    let (s3_clip, _) = body_clip_and_elapsed(&bridge);
    assert_eq!(s3_clip.as_deref(), Some(expected_end_clip.as_str()));
}
