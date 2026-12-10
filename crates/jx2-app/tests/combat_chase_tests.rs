use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::{CombatAction, CombatInputOutcome, GameSession};
use jx2_combat::{CastDecision, CastRejection, CastTarget};
use jx2_nav::WorldPathGraph;
use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcDeathSync, S2cNpcNormalSync,
    S2cNpcRemoveSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_quest::QuestActionPoint;
use jx2_render::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const HOSTILE_ID: u32 = 0x2001;
const HOSTILE_ID_2: u32 = 0x2002;
const SKILL_NORMAL_ATTACK: u16 = 1;
const TICK_STEP: Duration = Duration::from_millis(56);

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

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly: {packet:?}"
    );
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn local_player_sync_packet(player_id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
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
        field_1f: 100,
        life: 100,
        field_27: 100,
        mana: 100,
        field_2f: 0,
        attr_11_raw: 100,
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
        name: "HeroLocal".to_string(),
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

fn hostile_npc_packet(id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind: 0,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 2,
        command_params: [0; 5],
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
        name: format!("Hostile{id}"),
    }))
}

fn setup_session() -> (GameSession, IsometricCamera) {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, LOCAL_MPS),
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(SKILL_NORMAL_ATTACK, 1);
    assert!(session.select_left_skill(SKILL_NORMAL_ATTACK, None));
    assert!(session.select_skill(SKILL_NORMAL_ATTACK));
    let _ = session.drain_outbound_packets();
    let camera = IsometricCamera::with_focus(LOCAL_MPS.0, LOCAL_MPS.1, 1280, 720);
    (session, camera)
}

fn local_mps(session: &GameSession) -> (i32, i32) {
    let key = session
        .sim
        .world
        .local_player
        .expect("local player must be bound");
    let pos = session
        .sim
        .world
        .get(key)
        .expect("local entity must exist")
        .mps_pos();
    (pos.x, pos.y)
}

fn local_distance_to(session: &GameSession, target_mps: (i32, i32)) -> i32 {
    let pos = local_mps(session);
    let dx = f64::from(pos.0 - target_mps.0);
    let dy = f64::from(pos.1 - target_mps.1);
    (dx * dx + dy * dy).sqrt().round() as i32
}

fn is_attack_on(pkt: &ClientPacket, skill_id: u16, target_dw_id: u32) -> bool {
    matches!(
        pkt,
        ClientPacket::NpcCommandSync(cmd)
            if cmd.cmd_kind == NpcCommandKind::Attack
                && cmd.param_x == -1
                && cmd.param_y == target_dw_id as i32
                && (cmd.param_z & 0xffff) == i32::from(skill_id)
    )
}

fn assert_chase_converges_and_attacks(
    session: &mut GameSession,
    camera: &IsometricCamera,
    action: CombatAction,
    target_id: u32,
    target_mps: (i32, i32),
) {
    let max_range_mps = match session.check_cast(SKILL_NORMAL_ATTACK, CastTarget::Entity(target_id))
    {
        CastDecision::Rejected(CastRejection::OutOfRange { max_range_mps, .. }) => max_range_mps,
        other => panic!("target must start out of range, got {other:?}"),
    };

    let outcome = session.handle_combat_action(action, camera, Some(target_id), None);
    assert_eq!(
        outcome,
        CombatInputOutcome::Moved(true),
        "out-of-range targeted action must start chase"
    );

    let initial_packets = session.drain_outbound_packets();
    assert!(
        initial_packets
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::MoveTo)),
        "chase start must emit C2S 0x23 MoveTo approach command"
    );
    assert!(
        !initial_packets
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Attack)),
        "out-of-range chase start must not emit C2S 0x23 attack yet"
    );

    let mut now = Instant::now();
    let mut emitted_attack = false;
    for _ in 0..80 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, camera);
        let packets = session.drain_outbound_packets();
        if packets
            .iter()
            .any(|p| is_attack_on(p, SKILL_NORMAL_ATTACK, target_id))
        {
            emitted_attack = true;
            assert!(
                local_distance_to(session, target_mps) <= max_range_mps.max(50),
                "attack must fire once local player enters <= max_range_mps"
            );
            break;
        }
    }
    assert!(
        emitted_attack,
        "chase must close distance over 18 TPS ticks and emit C2S 0x23 attack"
    );

    // Pending chase must be cleared after firing so subsequent ticks do not re-emit C2S 0x23.
    for _ in 0..10 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "cleared chase must not emit a duplicate C2S 0x23"
        );
    }
}

#[test]
fn mouse_force1_out_of_range_chases_then_emits_attack() {
    let (mut session, camera) = setup_session();
    let target_mps = (LOCAL_MPS.0 + 320, LOCAL_MPS.1);
    feed_s2c(&mut session, &hostile_npc_packet(HOSTILE_ID, target_mps));

    assert_chase_converges_and_attacks(
        &mut session,
        &camera,
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        HOSTILE_ID,
        target_mps,
    );
}

#[test]
fn mouse_action_targeted_out_of_range_chases_then_emits_attack() {
    let (mut session, camera) = setup_session();
    let target_mps = (LOCAL_MPS.0 + 320, LOCAL_MPS.1);
    feed_s2c(&mut session, &hostile_npc_packet(HOSTILE_ID, target_mps));

    assert_chase_converges_and_attacks(
        &mut session,
        &camera,
        CombatAction::MouseAction {
            logical: (640.0, 360.0),
        },
        HOSTILE_ID,
        target_mps,
    );
}

#[test]
fn click_move_cancels_pending_chase_without_delayed_attack() {
    let (mut session, camera) = setup_session();
    let target_mps = (LOCAL_MPS.0 + 300, LOCAL_MPS.1);
    feed_s2c(&mut session, &hostile_npc_packet(HOSTILE_ID, target_mps));

    let outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(HOSTILE_ID),
        None,
    );
    assert_eq!(outcome, CombatInputOutcome::Moved(true));
    let _ = session.drain_outbound_packets();

    // Advance past the move debounce window before issuing the manual click-move.
    let mut now = Instant::now();
    for _ in 0..5 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let _ = session.drain_outbound_packets();
    }

    // Click-move to a distinct ground point within melee range of the target so the player
    // still walks into range; if chase were not cancelled, C2S 0x23 would fire.
    let click_dest_mps = (target_mps.0 - 24, target_mps.1 + 16);
    let click_screen =
        camera.world_to_screen(WorldMpsCoord::new(click_dest_mps.0, click_dest_mps.1, 0));
    assert!(
        session.request_click_move(&camera, click_screen),
        "request_click_move must succeed and cancel pending chase"
    );
    let _ = session.drain_outbound_packets();

    for _ in 0..80 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "cancelled chase must never emit a delayed C2S 0x23"
        );
    }
    assert!(
        local_distance_to(&session, target_mps) <= 64,
        "manual click-move must have walked into range to prove cancellation is non-vacuous"
    );
}

#[test]
fn target_death_and_removal_cancel_pending_chase() {
    let (mut session, camera) = setup_session();
    let target_mps = (LOCAL_MPS.0 + 300, LOCAL_MPS.1);
    feed_s2c(&mut session, &hostile_npc_packet(HOSTILE_ID, target_mps));

    assert_eq!(
        session.handle_combat_action(
            CombatAction::MouseForce1 {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_ID),
            None,
        ),
        CombatInputOutcome::Moved(true)
    );
    let _ = session.drain_outbound_packets();

    // S2C 0x2a (target death) must eagerly cancel pending chase, even if the same dw_id
    // immediately re-spawns alive in melee range before the next tick.
    feed_s2c(
        &mut session,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: HOSTILE_ID,
            param: 0,
        }),
    );
    let cur = local_mps(&session);
    feed_s2c(
        &mut session,
        &hostile_npc_packet(HOSTILE_ID, (cur.0 + 32, cur.1)),
    );
    assert!(
        matches!(
            session.check_cast(SKILL_NORMAL_ATTACK, CastTarget::Entity(HOSTILE_ID)),
            CastDecision::Admitted(_)
        ),
        "re-spawned target must be alive and attackable in melee range"
    );
    let _ = session.drain_outbound_packets();

    let mut now = Instant::now();
    for _ in 0..20 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "dead target chase must be eagerly cleared and not fire C2S 0x23 on re-spawn"
        );
    }

    // Spawn a second out-of-range hostile NPC and prove S2C 0x29 (removal) eagerly clears chase.
    let cur = local_mps(&session);
    let target2_mps = (cur.0 + 320, cur.1);
    feed_s2c(&mut session, &hostile_npc_packet(HOSTILE_ID_2, target2_mps));
    assert_eq!(
        session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_ID_2),
            None,
        ),
        CombatInputOutcome::Moved(true)
    );
    let _ = session.drain_outbound_packets();

    feed_s2c(
        &mut session,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: HOSTILE_ID_2 }),
    );
    let cur = local_mps(&session);
    feed_s2c(
        &mut session,
        &hostile_npc_packet(HOSTILE_ID_2, (cur.0 + 32, cur.1)),
    );
    assert!(
        matches!(
            session.check_cast(SKILL_NORMAL_ATTACK, CastTarget::Entity(HOSTILE_ID_2)),
            CastDecision::Admitted(_)
        ),
        "re-spawned target 2 must be alive and attackable in melee range"
    );
    let _ = session.drain_outbound_packets();

    for _ in 0..20 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "removed target chase must be eagerly cleared and not fire C2S 0x23 on re-spawn"
        );
    }
}

#[test]
fn sync_world_cancels_pending_chase_without_delayed_attack() {
    let (mut session, camera) = setup_session();
    let far_mps = (LOCAL_MPS.0 + 320, LOCAL_MPS.1);
    feed_s2c(&mut session, &hostile_npc_packet(HOSTILE_ID, far_mps));

    assert_eq!(
        session.handle_combat_action(
            CombatAction::MouseForce1 {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_ID),
            None,
        ),
        CombatInputOutcome::Moved(true)
    );
    let _ = session.drain_outbound_packets();

    // Map change clears pending chase even if the same dw_id spawns in melee range on the new map.
    feed_s2c(&mut session, &sync_world_packet(101, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, LOCAL_MPS),
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(SKILL_NORMAL_ATTACK, 1);
    assert!(session.select_left_skill(SKILL_NORMAL_ATTACK, None));
    assert!(session.select_skill(SKILL_NORMAL_ATTACK));
    feed_s2c(
        &mut session,
        &hostile_npc_packet(HOSTILE_ID, (LOCAL_MPS.0 + 32, LOCAL_MPS.1)),
    );
    let _ = session.drain_outbound_packets();

    let mut now = Instant::now();
    for _ in 0..10 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "SyncWorld must clear pending chase and never fire a delayed C2S 0x23"
        );
    }
}

#[test]
fn cross_map_and_quest_navigation_cancel_pending_chase() {
    let (mut session, camera) = setup_session();
    let world_path = WorldPathGraph::parse(
        concat!(
            "SourceMapId\tSourceMapString\tTargetMapId\tTargetMapString\tType\tSourceScriptFile\tScrollType\tNpcName_0\tPosition_0\tSelIndexs_0\n",
            "100\tQuanzhou\t200\tBianjing\t3\t\\script\\trap\\100_to_200.lua\t\t\t10;10\t\n",
        ),
        None,
    )
    .expect("parse fixture WorldPathGraph");
    session.attach_world_path(world_path);
    assert!(session.sim.world.obstacle_grid.is_none());

    let mut now = Instant::now();
    let target_mps = (LOCAL_MPS.0 + 300, LOCAL_MPS.1);
    feed_s2c(&mut session, &hostile_npc_packet(HOSTILE_ID, target_mps));

    // 1) Quest action point navigation (no-grid fallback) cancels pending chase.
    assert_eq!(
        session.handle_combat_action(
            CombatAction::MouseForce1 {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_ID),
            None,
        ),
        CombatInputOutcome::Moved(true)
    );
    let _ = session.drain_outbound_packets();
    for _ in 0..5 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let _ = session.drain_outbound_packets();
    }

    const QUEST_NPC_ID: u32 = 0x2003;
    let quest_target_mps = (target_mps.0 - 24, target_mps.1 + 16);
    feed_s2c(
        &mut session,
        &hostile_npc_packet(QUEST_NPC_ID, quest_target_mps),
    );
    let quest_point = QuestActionPoint {
        display_text: String::new(),
        npc_name: format!("Hostile{QUEST_NPC_ID}"),
        action: String::new(),
    };
    assert!(
        session
            .navigate_to_quest_action_point(&quest_point)
            .expect("same-map quest navigation without grid must succeed"),
        "quest navigation must issue movement"
    );
    let _ = session.drain_outbound_packets();

    for _ in 0..80 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "quest navigation must cancel pending chase without firing C2S 0x23"
        );
    }
    assert!(
        local_distance_to(&session, target_mps) <= 64,
        "quest navigation must have walked into melee range to prove cancellation is non-vacuous"
    );

    // 2) Same-map no-grid start_cross_map_auto_move cancels pending chase.
    let cur = local_mps(&session);
    let target2_mps = (cur.0 + 300, cur.1);
    feed_s2c(&mut session, &hostile_npc_packet(HOSTILE_ID_2, target2_mps));
    assert_eq!(
        session.handle_combat_action(
            CombatAction::MouseForce1 {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_ID_2),
            None,
        ),
        CombatInputOutcome::Moved(true)
    );
    let _ = session.drain_outbound_packets();
    for _ in 0..5 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let _ = session.drain_outbound_packets();
    }

    session
        .start_cross_map_auto_move(100, (target2_mps.0 - 24, target2_mps.1))
        .expect("same-map no-grid cross-map API must succeed");
    let _ = session.drain_outbound_packets();
    for _ in 0..80 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "same-map start_cross_map_auto_move must cancel pending chase"
        );
    }
    assert!(
        local_distance_to(&session, target2_mps) <= 64,
        "same-map cross-map move must have walked into melee range"
    );

    // 3) Cross-map route launch cancels pending chase and keeps the plan active.
    let cur = local_mps(&session);
    let far_target_mps = (cur.0 + 320, cur.1);
    feed_s2c(
        &mut session,
        &hostile_npc_packet(HOSTILE_ID_2, far_target_mps),
    );
    assert_eq!(
        session.handle_combat_action(
            CombatAction::MouseForce1 {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_ID_2),
            None,
        ),
        CombatInputOutcome::Moved(true)
    );
    let _ = session.drain_outbound_packets();
    for _ in 0..5 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let _ = session.drain_outbound_packets();
    }

    session
        .start_cross_map_auto_move(200, (640, 640))
        .expect("cross-map route 100 -> 200 must start");
    assert!(session.has_active_cross_map_plan());
    let cur = local_mps(&session);
    feed_s2c(
        &mut session,
        &hostile_npc_packet(HOSTILE_ID_2, (cur.0 + 32, cur.1)),
    );
    assert!(matches!(
        session.check_cast(SKILL_NORMAL_ATTACK, CastTarget::Entity(HOSTILE_ID_2)),
        CastDecision::Admitted(_)
    ));
    let _ = session.drain_outbound_packets();

    for _ in 0..15 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "cross-map navigation must cancel pending chase without firing C2S 0x23"
        );
    }
    assert!(
        session.has_active_cross_map_plan(),
        "cross-map plan must remain active without being hijacked by pending chase"
    );
}

#[test]
fn direct_request_cast_cancels_pending_chase() {
    let (mut session, camera) = setup_session();
    let target_mps = (LOCAL_MPS.0 + 320, LOCAL_MPS.1);
    feed_s2c(&mut session, &hostile_npc_packet(HOSTILE_ID, target_mps));

    assert_eq!(
        session.handle_combat_action(
            CombatAction::MouseForce1 {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_ID),
            None,
        ),
        CombatInputOutcome::Moved(true)
    );
    let _ = session.drain_outbound_packets();

    let decision = session.request_cast(
        SKILL_NORMAL_ATTACK,
        CastTarget::GroundMps {
            x: LOCAL_MPS.0 + 16,
            y: LOCAL_MPS.1,
        },
    );
    assert!(matches!(decision, CastDecision::Admitted(_)));
    let _ = session.drain_outbound_packets();

    let cur = local_mps(&session);
    feed_s2c(
        &mut session,
        &hostile_npc_packet(HOSTILE_ID, (cur.0 + 32, cur.1)),
    );

    let mut now = Instant::now();
    for _ in 0..40 {
        now += TICK_STEP;
        let _ = session.update_simulated(TICK_STEP, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "admitted direct request_cast must clear pending chase without delayed C2S 0x23"
        );
    }
}
