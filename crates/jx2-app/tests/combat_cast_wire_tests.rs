//! `TASK-13-06-02`: Integration tests for `GameSession::request_cast` outbound `0x23`
//! attack packet emission and `WorldSyncHandler::on_npc_command_sync` inbound `0x26`
//! typed attack target routing.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use jx2_app::game_loop::TICK_DURATION;
use jx2_app::GameSession;
use jx2_combat::{CastDecision, CastRejection, CastTarget};
use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync, S2cNpcNormalSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sOpcode, ClientPacket, ProtocolDispatcher, S2cSyncWorld, ServerPacket, WireAttackTarget,
};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{dir64_from_delta, NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const HOSTILE_NEAR_ID: u32 = 0x2001;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-13-06-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-13-06-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-13-06-02: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_packet(sim: &mut WorldSimulation, packet: &ServerPacket) -> bool {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    sim.feed_network_frame(&bytes)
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
        field_1f: 0,
        life: 100,
        field_27: 0,
        mana: 100,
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

fn npc_sync_packet(id: u32, mps: (i32, i32), kind: u8, camp: u8) -> ServerPacket {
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
        kind,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp,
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
        name: format!("Npc{id}"),
    }))
}

fn setup_session() -> GameSession {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    assert!(feed_packet(
        &mut session.sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    session
}

#[test]
fn cast_request_uses_attack_command_and_inbound_uses_same_target_kind() {
    let mut session = setup_session();
    session.sim.world.local_skills.apply_learned_level(1, 1);

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));

    // 1. Valid Entity request_cast queues one 26-byte C2S 0x23 cmd 3 with EntityId.
    let entity_decision = session.request_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(entity_decision, CastDecision::Admitted(_)),
        "expected Admitted, got {entity_decision:?}"
    );
    let entity_packets = session.drain_outbound_packets();
    assert_eq!(entity_packets.len(), 1);
    let mut encoder = ProtocolDispatcher::new();
    match &entity_packets[0] {
        ClientPacket::NpcCommandSync(cmd) => {
            assert_eq!(cmd.wire_size(), 26);
            assert_eq!(cmd.cmd_kind, NpcCommandKind::Attack);
            assert_eq!(cmd.param_z, (1 << 16) | 1);
            let decoded = cmd.decode_attack().expect("must decode as attack");
            assert_eq!(decoded.skill_id, 1);
            assert_eq!(decoded.skill_level, 1);
            assert_eq!(decoded.target, WireAttackTarget::EntityId(HOSTILE_NEAR_ID));
            let raw = encoder
                .encode_c2s(&entity_packets[0])
                .expect("C2S NpcCommandSync must encode");
            assert_eq!(raw.len(), 26);
            assert_eq!(raw[0], u8::from(C2sOpcode::NpcCommandSync));
        }
        other => panic!("expected ClientPacket::NpcCommandSync, got {other:?}"),
    }

    let local_key = session.sim.world.local_player.expect("local player");
    let total_frames = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .active_cast
        .expect("active_cast attached")
        .total_frames;
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    for _ in 0..total_frames {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    assert_eq!(
        session
            .sim
            .world
            .get(local_key)
            .expect("local entity")
            .doing,
        NpcDoing::Stand
    );

    // 2. Valid GroundMps request_cast queues one 26-byte C2S 0x23 cmd 3 with GroundMps.
    let ground_decision = session.request_cast(
        1,
        CastTarget::GroundMps {
            x: near_pos.0,
            y: near_pos.1,
        },
    );
    assert!(
        matches!(ground_decision, CastDecision::Admitted(_)),
        "expected Admitted, got {ground_decision:?}"
    );
    let ground_packets = session.drain_outbound_packets();
    assert_eq!(ground_packets.len(), 1);
    match &ground_packets[0] {
        ClientPacket::NpcCommandSync(cmd) => {
            assert_eq!(cmd.wire_size(), 26);
            assert_eq!(cmd.cmd_kind, NpcCommandKind::Attack);
            assert_eq!(cmd.param_z, (1 << 16) | 1);
            let decoded = cmd.decode_attack().expect("must decode as attack");
            assert_eq!(
                decoded.target,
                WireAttackTarget::GroundMps {
                    x: near_pos.0,
                    y: near_pos.1,
                }
            );
            let raw = encoder
                .encode_c2s(&ground_packets[0])
                .expect("C2S NpcCommandSync must encode");
            assert_eq!(raw.len(), 26);
            assert_eq!(raw[0], u8::from(C2sOpcode::NpcCommandSync));
        }
        other => panic!("expected ClientPacket::NpcCommandSync, got {other:?}"),
    }

    // 3. Rejected request_cast queues zero packets.
    let rejected = session.request_cast(24, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert_eq!(
        rejected,
        CastDecision::Rejected(CastRejection::SkillNotLearned)
    );
    assert!(session.drain_outbound_packets().is_empty());

    // 4. Inbound 0x26 cmd 3 for local player is filtered.
    let filtered_before = session.sim.sync.stats.filtered_local_commands;
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: LOCAL_PLAYER_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: HOSTILE_NEAR_ID as i32,
            param_z: (3 << 16) | 1,
            extra: 0,
            skill_params: None,
        })
    ));
    assert_eq!(
        session.sim.sync.stats.filtered_local_commands,
        filtered_before + 1
    );

    // 5. Inbound 0x26 cmd 3 for remote NPC updates last_attack_target (EntityId vs GroundMps)
    //    and last_skill_id/last_skill_level.
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: LOCAL_PLAYER_ID as i32,
            param_z: (5 << 16) | 42,
            extra: 0,
            skill_params: None,
        })
    ));
    let remote_key = session
        .sim
        .world
        .get_by_dw_id(HOSTILE_NEAR_ID)
        .expect("remote NPC must exist");
    let remote = session.sim.world.get(remote_key).expect("remote entity");
    assert_eq!(remote.doing, NpcDoing::Attack);
    assert_eq!(remote.last_skill_id, 42);
    assert_eq!(remote.last_skill_level, 5);
    assert_eq!(
        remote.last_attack_target,
        Some(WireAttackTarget::EntityId(LOCAL_PLAYER_ID))
    );
    let expected_entity_dir =
        dir64_from_delta(ACTIVE_MPS.0 - near_pos.0, ACTIVE_MPS.1 - near_pos.1);
    let bogus_raw_dir = dir64_from_delta(-1 - near_pos.0, LOCAL_PLAYER_ID as i32 - near_pos.1);
    assert_ne!(expected_entity_dir, bogus_raw_dir);
    assert_eq!(remote.dir, expected_entity_dir);

    let ground_x = near_pos.0 + 16;
    let ground_y = near_pos.1 - 16;
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: ground_x,
            param_y: ground_y,
            param_z: (7 << 16) | 99,
            extra: 0,
            skill_params: None,
        })
    ));
    let remote = session.sim.world.get(remote_key).expect("remote entity");
    assert_eq!(remote.doing, NpcDoing::Attack);
    assert_eq!(remote.last_skill_id, 99);
    assert_eq!(remote.last_skill_level, 7);
    assert_eq!(
        remote.last_attack_target,
        Some(WireAttackTarget::GroundMps {
            x: ground_x,
            y: ground_y,
        })
    );
    assert_eq!(
        remote.dir,
        dir64_from_delta(ground_x - near_pos.0, ground_y - near_pos.1)
    );

    // 6. Step 1.1 & guard invariants:
    //    - Timed attack completion returns to Stand and clears last_attack_target.
    let attack_frames = remote
        .active_cast
        .map_or(remote.total_frames, |c| c.total_frames)
        .max(1);
    session.sim.step_ticks(attack_frames);
    let remote = session.sim.world.get(remote_key).expect("remote entity");
    assert_eq!(remote.doing, NpcDoing::Stand);
    assert_eq!(remote.last_attack_target, None);

    //    - Rejected Attack while Hurt leaves last_attack_target and skill fields untouched.
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Hurt,
            param_x: 0,
            param_y: 10,
            param_z: 0,
            extra: 0,
            skill_params: None,
        })
    ));
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: LOCAL_PLAYER_ID as i32,
            param_z: (9 << 16) | 77,
            extra: 0,
            skill_params: None,
        })
    ));
    let remote = session.sim.world.get(remote_key).expect("remote entity");
    assert_eq!(remote.doing, NpcDoing::Hurt);
    assert_eq!(remote.last_skill_id, 99);
    assert_eq!(remote.last_skill_level, 7);
    assert_eq!(remote.last_attack_target, None);

    //    - Explicit Stand (0x12) and Death (0x08) clear last_attack_target, and rejected
    //      Attack while Death does not overwrite skill fields or re-populate last_attack_target.
    let hurt_frames = remote.total_frames.max(1);
    session.sim.step_ticks(hurt_frames);
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: LOCAL_PLAYER_ID as i32,
            param_z: (4 << 16) | 55,
            extra: 0,
            skill_params: None,
        })
    ));
    assert_eq!(
        session
            .sim
            .world
            .get(remote_key)
            .expect("remote entity")
            .last_attack_target,
        Some(WireAttackTarget::EntityId(LOCAL_PLAYER_ID))
    );
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Unknown(0x12),
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        })
    ));
    let remote = session.sim.world.get(remote_key).expect("remote entity");
    assert_eq!(remote.doing, NpcDoing::Stand);
    assert_eq!(remote.last_attack_target, None);

    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: LOCAL_PLAYER_ID as i32,
            param_z: (4 << 16) | 55,
            extra: 0,
            skill_params: None,
        })
    ));
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Death,
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        })
    ));
    let remote = session.sim.world.get(remote_key).expect("remote entity");
    assert_eq!(remote.doing, NpcDoing::Death);
    assert_eq!(remote.last_attack_target, None);

    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: LOCAL_PLAYER_ID as i32,
            param_z: (8 << 16) | 88,
            extra: 0,
            skill_params: None,
        })
    ));
    let remote = session.sim.world.get(remote_key).expect("remote entity");
    assert_eq!(remote.doing, NpcDoing::Death);
    assert_eq!(remote.last_skill_id, 55);
    assert_eq!(remote.last_skill_level, 4);
    assert_eq!(remote.last_attack_target, None);
}

#[test]
fn trap_target_cast_resolves_ground_object_and_emits_cursor_token() {
    use jx2_combat::{SkillCombatRow, SkillDef};
    use jx2_protocol::obj::S2cObjSyncPayload;

    let mut session = setup_session();
    let skill_id = 60064u16;
    session.sim.world.skills.insert(SkillDef {
        id: skill_id,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    session.sim.world.skills.insert_combat_row(
        skill_id,
        SkillCombatRow {
            target_type: 3,
            weapon_limit: -1,
            use_range: 300,
            cast_in_city: true,
            ..SkillCombatRow::default()
        },
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(skill_id, 1);

    session
        .sim
        .world
        .ground_objects
        .apply_add(&S2cObjSyncPayload {
            dir: 0,
            obj_id: 77,
            data_id: 1,
            map_x: ACTIVE_MPS.0 + 32,
            map_y: ACTIVE_MPS.1,
            param1: 0,
            param0: 0,
            state: 0,
            color_or_flag: 0,
            sound_flag: false,
            have_name: false,
            raw_name: Vec::new(),
        });

    assert_eq!(
        session.request_cast(
            skill_id,
            CastTarget::GroundMps {
                x: ACTIVE_MPS.0 + 32,
                y: ACTIVE_MPS.1,
            },
        ),
        CastDecision::Rejected(CastRejection::RequiresTrapTarget)
    );
    assert!(session.drain_outbound_packets().is_empty());

    assert_eq!(
        session.request_cast(skill_id, CastTarget::Trap(999)),
        CastDecision::Rejected(CastRejection::TargetNotFound)
    );
    assert!(session.drain_outbound_packets().is_empty());

    let decision = session.request_cast(skill_id, CastTarget::Trap(77));
    match decision {
        CastDecision::Admitted(admitted) => {
            assert_eq!(admitted.target, CastTarget::Trap(77));
        }
        other => panic!("expected Admitted, got {other:?}"),
    }
    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 1);
    match &packets[0] {
        ClientPacket::NpcCommandSync(cmd) => {
            assert_eq!(cmd.param_x, -2);
            assert_eq!(cmd.param_y, 77);
            let decoded = cmd.decode_attack().expect("must decode as attack");
            assert_eq!(decoded.target, WireAttackTarget::CursorToken(77));
        }
        other => panic!("expected ClientPacket::NpcCommandSync, got {other:?}"),
    }
}

#[test]
fn burst_mode_1_request_cast_interrupts_while_on_cooldown_and_emits_attack_packet() {
    let mut session = setup_session();
    let skill_id = 1942u16;
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(skill_id, 1);

    let local_key = session.sim.world.local_player.expect("local player");
    if let Some(entity) = session.sim.world.get_mut(local_key) {
        entity.vital_sync.mana = Some(10_000);
        entity.vital_sync.max_mana = Some(10_000);
    }

    let target = CastTarget::GroundMps {
        x: ACTIVE_MPS.0 + 32,
        y: ACTIVE_MPS.1,
    };
    let first = session.request_cast(skill_id, target);
    assert!(
        matches!(first, CastDecision::Admitted(_)),
        "expected Admitted on initial cast of 1942, got {first:?}"
    );
    let initial_packets = session.drain_outbound_packets();
    assert_eq!(initial_packets.len(), 1);

    let remaining = session.sim.world.cooldowns.remaining_ticks(
        skill_id,
        session.sim.loop_rate,
        &session.sim.world.skill_mutex,
    );
    assert!(
        remaining > 0,
        "expected skill 1942 to be on cooldown after initial cast, got remaining={remaining}"
    );

    let release_frame = {
        let e = session.sim.world.get(local_key).expect("local entity");
        assert_eq!(e.doing, NpcDoing::Attack);
        let cast = e.active_cast.expect("active_cast attached");
        assert_eq!(cast.skill_id, skill_id);
        assert!(
            e.cur_frame < cast.release_frame,
            "expected cur_frame ({}) < release_frame ({})",
            e.cur_frame,
            cast.release_frame
        );
        cast.release_frame
    };

    let second = session.request_cast(skill_id, target);
    match second {
        CastDecision::Admitted(admitted) => {
            assert_eq!(admitted.skill_id, skill_id);
        }
        other => panic!("expected Admitted interrupt for 1942 while on cooldown, got {other:?}"),
    }

    let e = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(e.cur_frame, release_frame);
    let cast = e.active_cast.expect("active_cast preserved");
    assert_eq!(cast.skill_id, skill_id);

    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 1);
    match &packets[0] {
        ClientPacket::NpcCommandSync(cmd) => {
            let decoded = cmd.decode_attack().expect("must decode as attack");
            assert_eq!(decoded.skill_id, skill_id);
        }
        other => panic!("expected ClientPacket::NpcCommandSync, got {other:?}"),
    }
}

#[test]
fn combo_type13_request_cast_advances_unlearned_next_skill_and_resets_on_expiry() {
    use jx2_combat::{SkillCombatRow, SkillDef};

    let mut session = setup_session();
    let (skill_a, skill_b, skill_c) = (60101u16, 60102u16, 60103u16);
    for (id, next_skill_id, next_skill_wait_time) in [
        (skill_a, skill_b, 60),
        (skill_b, skill_c, 60),
        (skill_c, 0, 0),
    ] {
        session.sim.world.skills.insert(SkillDef {
            id,
            skill_type: 13,
            style1: 0,
            route: 0,
            max_level: 10,
            max_expand_level: 10,
        });
        session.sim.world.skills.insert_combat_row(
            id,
            SkillCombatRow {
                use_range: 300,
                burst_time: 2,
                ankylose_time: 0,
                next_skill_id,
                next_skill_wait_time,
                weapon_limit: -1,
                cast_in_city: true,
                target_type: 2,
                ..SkillCombatRow::default()
            },
        );
    }
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(skill_a, 3);

    let local_key = session.sim.world.local_player.expect("local player");
    if let Some(entity) = session.sim.world.get_mut(local_key) {
        entity.vital_sync.mana = Some(10_000);
        entity.vital_sync.max_mana = Some(10_000);
    }

    let target = CastTarget::GroundMps {
        x: ACTIVE_MPS.0 + 32,
        y: ACTIVE_MPS.1,
    };

    // 1. Cast root A -> emits A at level 3 and arms combo window for B.
    match session.request_cast(skill_a, target) {
        CastDecision::Admitted(admitted) => {
            assert_eq!(admitted.skill_id, skill_a);
            assert_eq!(admitted.skill_level, 3);
        }
        other => panic!("expected Admitted for root skill A, got {other:?}"),
    }
    let pkts_a = session.drain_outbound_packets();
    assert_eq!(pkts_a.len(), 1);
    match &pkts_a[0] {
        ClientPacket::NpcCommandSync(cmd) => {
            let decoded = cmd.decode_attack().expect("must decode as attack");
            assert_eq!(decoded.skill_id, skill_a);
            assert_eq!(decoded.skill_level, 3);
        }
        other => panic!("expected ClientPacket::NpcCommandSync, got {other:?}"),
    }

    // 2. Step enough ticks for cast/cooldown to complete while staying inside wait window (60).
    session.sim.step_ticks(4);
    match session.request_cast(skill_a, target) {
        CastDecision::Admitted(admitted) => {
            assert_eq!(admitted.skill_id, skill_b);
            assert_eq!(admitted.skill_level, 3);
        }
        other => panic!("expected Admitted for unlearned combo step B, got {other:?}"),
    }
    let pkts_b = session.drain_outbound_packets();
    assert_eq!(pkts_b.len(), 1);
    match &pkts_b[0] {
        ClientPacket::NpcCommandSync(cmd) => {
            let decoded = cmd.decode_attack().expect("must decode as attack");
            assert_eq!(decoded.skill_id, skill_b);
            assert_eq!(decoded.skill_level, 3);
        }
        other => panic!("expected ClientPacket::NpcCommandSync, got {other:?}"),
    }

    // 3. Advance past B's expire_tick (> 60 ticks) -> must fall back to A instead of C.
    session.sim.step_ticks(61);
    match session.request_cast(skill_a, target) {
        CastDecision::Admitted(admitted) => {
            assert_eq!(admitted.skill_id, skill_a);
            assert_eq!(admitted.skill_level, 3);
        }
        other => panic!("expected Admitted fallback to A after expiry, got {other:?}"),
    }
    let pkts_reset = session.drain_outbound_packets();
    assert_eq!(pkts_reset.len(), 1);
    match &pkts_reset[0] {
        ClientPacket::NpcCommandSync(cmd) => {
            let decoded = cmd.decode_attack().expect("must decode as attack");
            assert_eq!(decoded.skill_id, skill_a);
            assert_eq!(decoded.skill_level, 3);
        }
        other => panic!("expected ClientPacket::NpcCommandSync, got {other:?}"),
    }
}
