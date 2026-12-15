//! `TASK-13-07-02`: Integration tests for `GameSession::request_cast` cast stage
//! progression (`Attack` -> `Cast` -> `Stand`) driven by `GameSession::update_simulated`,
//! zero-tick render idempotency, and `S2C 0x26` `Hurt` interruption.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::game_loop::TICK_DURATION;
use jx2_app::GameSession;
use jx2_combat::{CastDecision, CastRejection, CastTarget, MissilePhase};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_EQUIP};
use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync, S2cNpcNormalSync,
    S2cNpcTagValueSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    ItemGridCoord, ProtocolDispatcher, S2cItemSync, S2cSyncWorld, ServerPacket, WireAttackTarget,
};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{CastReleaseEvent, NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const HOSTILE_NEAR_ID: u32 = 0x2001;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-13-07-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-13-07-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-13-07-02: cannot open {pak_name}: {e}"));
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

fn feed_session_packet(session: &mut GameSession, packet: &ServerPacket) -> bool {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    session.feed_network_frame(&bytes)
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
fn accepted_cast_releases_once_and_completes_on_world_ticks() {
    let mut session = setup_session();
    session.sim.world.local_skills.apply_learned_level(1, 1);

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let target_key = session
        .sim
        .world
        .get_by_dw_id(HOSTILE_NEAR_ID)
        .expect("target npc must exist");
    let initial_life = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .life_percent;
    let initial_target_life = session
        .sim
        .world
        .get(target_key)
        .expect("target entity")
        .life_percent;
    assert_eq!(initial_life, 100);
    assert_eq!(initial_target_life, 100);

    let fallback_cd = session
        .sim
        .world
        .skills
        .combat_row(1)
        .and_then(|row| {
            row.default_attribs
                .iter()
                .rev()
                .find(|(k, _)| k == "skill_cast_interval")
                .map(|(_, v)| *v)
        })
        .unwrap_or(0);
    let expected_cooldown_delay_ticks = match session.sim.resolve_skill_level(1, 1) {
        Some(Ok(data)) => data
            .attr_value("skill_cast_interval")
            .unwrap_or(fallback_cd),
        _ => fallback_cd,
    };

    // 1. Admitted cast enters Attack with populated ActiveCastState.
    let decision = session.request_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected Admitted, got {decision:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);

    let local = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(local.doing, NpcDoing::Attack);
    assert_eq!(local.cur_frame, 0);
    assert_eq!(local.life_percent, initial_life);
    assert_eq!(
        session
            .sim
            .world
            .get(target_key)
            .expect("target entity")
            .life_percent,
        initial_target_life
    );
    let cast = local.active_cast.expect("active_cast must be attached");
    assert_eq!(cast.skill_id, 1);
    assert_eq!(cast.skill_level, 1);
    assert_eq!(cast.target, WireAttackTarget::EntityId(HOSTILE_NEAR_ID));
    assert!(
        cast.release_frame > 1,
        "test requires release_frame > 1 to test pre-release ticks and Hurt interruption"
    );
    let expected_ankylose_frames = session
        .sim
        .world
        .skills
        .combat_row(1)
        .map_or(0, |r| r.ankylose_time)
        .max(0) as u32;
    assert_eq!(
        cast.total_frames,
        cast.release_frame + expected_ankylose_frames
    );
    assert!(!cast.released);
    assert_eq!(cast.cooldown_delay_ticks, expected_cooldown_delay_ticks);
    let release_frame = cast.release_frame;
    let total_frames = cast.total_frames;

    // Inbound local 0x26 cmd 3 remains filtered and leaves active_cast intact.
    let filtered_before = session.sim.sync.stats.filtered_local_commands;
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: LOCAL_PLAYER_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: HOSTILE_NEAR_ID as i32,
            param_z: (1 << 16) | 1,
            extra: 0,
            skill_params: None,
        })
    ));
    assert_eq!(
        session.sim.sync.stats.filtered_local_commands,
        filtered_before + 1
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();

    // Extra zero-tick render steps produce zero releases and do not advance cur_frame.
    let _ = session.update_simulated(Duration::ZERO, now, &camera);
    let _ = session.sim.render_snapshot(&camera, 16.0);
    let local = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(local.doing, NpcDoing::Attack);
    assert_eq!(local.cur_frame, 0);
    assert_eq!(local.life_percent, initial_life);
    assert_eq!(
        session
            .sim
            .world
            .get(target_key)
            .expect("target entity")
            .life_percent,
        initial_target_life
    );
    assert!(session.sim.world.drain_cast_release_events().is_empty());

    // Advance to release_frame - 1 ticks: still Attack, zero releases.
    for _ in 0..(release_frame - 1) {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
        let local = session.sim.world.get(local_key).expect("local entity");
        assert_eq!(local.doing, NpcDoing::Attack);
        assert_eq!(local.life_percent, initial_life);
        assert_eq!(
            session
                .sim
                .world
                .get(target_key)
                .expect("target entity")
                .life_percent,
            initial_target_life
        );
        assert!(session.sim.world.drain_cast_release_events().is_empty());
    }

    // Advance to release_frame: emits 1 CastReleaseEvent and enters Cast.
    now += TICK_DURATION;
    let _ = session.update_simulated(TICK_DURATION, now, &camera);
    let releases = session.sim.world.drain_cast_release_events();
    assert_eq!(
        releases,
        vec![CastReleaseEvent {
            caster_dw_id: LOCAL_PLAYER_ID,
            skill_id: 1,
            skill_level: 1,
            target: WireAttackTarget::EntityId(HOSTILE_NEAR_ID),
            tick: session.sim.loop_rate,
        }]
    );
    let local = session.sim.world.get(local_key).expect("local entity");
    if total_frames > release_frame {
        assert_eq!(local.doing, NpcDoing::Cast);
        assert_eq!(local.cur_frame, release_frame);
        assert!(local.active_cast.expect("still casting").released);
    } else {
        assert_eq!(local.doing, NpcDoing::Stand);
        assert_eq!(local.cur_frame, 0);
        assert_eq!(local.active_cast, None);
    }
    assert_eq!(local.life_percent, initial_life);
    assert_eq!(
        session
            .sim
            .world
            .get(target_key)
            .expect("target entity")
            .life_percent,
        initial_target_life
    );

    // Extra zero-tick render steps at release boundary do not duplicate release or advance cur_frame.
    let _ = session.update_simulated(Duration::ZERO, now, &camera);
    let _ = session.sim.render_snapshot(&camera, 16.0);
    let local = session.sim.world.get(local_key).expect("local entity");
    if total_frames > release_frame {
        assert_eq!(local.doing, NpcDoing::Cast);
        assert_eq!(local.cur_frame, release_frame);
    } else {
        assert_eq!(local.doing, NpcDoing::Stand);
        assert_eq!(local.cur_frame, 0);
        assert_eq!(local.active_cast, None);
    }
    assert!(session.sim.world.drain_cast_release_events().is_empty());

    // Advance remaining ticks to total_frames: returns to Stand with active_cast cleared.
    for _ in release_frame..total_frames {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    let local = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(local.doing, NpcDoing::Stand);
    assert_eq!(local.cur_frame, 0);
    assert_eq!(local.active_cast, None);
    assert_eq!(local.life_percent, initial_life);
    assert_eq!(
        session
            .sim
            .world
            .get(target_key)
            .expect("target entity")
            .life_percent,
        initial_target_life
    );
    assert!(session.sim.world.drain_cast_release_events().is_empty());

    // 2. Interrupting the local player with S2C 0x26 Hurt (0x0a) before release_frame
    //    cancels the pending release without mutating life_percent.
    let remaining_cd = session.sim.world.cooldowns.remaining_ticks(
        1,
        session.sim.loop_rate,
        &session.sim.world.skill_mutex,
    );
    for _ in 0..remaining_cd {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }

    let decision2 = session.request_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision2, CastDecision::Admitted(_)),
        "expected second cast Admitted after cooldown, got {decision2:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);
    assert_eq!(
        session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Attack
    );

    // Advance 1 tick (< release_frame), then deliver S2C 0x26 Hurt (0x0a).
    now += TICK_DURATION;
    let _ = session.update_simulated(TICK_DURATION, now, &camera);
    assert!(session.sim.world.drain_cast_release_events().is_empty());

    let hurt_frames = 4i32;
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: LOCAL_PLAYER_ID,
            cmd_kind: NpcCommandKind::Hurt,
            param_x: 0,
            param_y: hurt_frames,
            param_z: 0,
            extra: 0,
            skill_params: None,
        })
    ));
    let local = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(local.doing, NpcDoing::Hurt);
    assert_eq!(local.active_cast, None);
    assert_eq!(local.life_percent, initial_life);
    assert_eq!(
        session
            .sim
            .world
            .get(target_key)
            .expect("target entity")
            .life_percent,
        initial_target_life
    );

    // Advance past both Hurt recovery and the original cast total_frames: zero releases emitted.
    for _ in 0..(hurt_frames as u32 + total_frames) {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    let local = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(local.doing, NpcDoing::Stand);
    assert_eq!(local.active_cast, None);
    assert_eq!(local.life_percent, initial_life);
    assert_eq!(
        session
            .sim
            .world
            .get(target_key)
            .expect("target entity")
            .life_percent,
        initial_target_life
    );
    assert!(session.sim.world.drain_cast_release_events().is_empty());
}

#[test]
fn request_cast_resolves_cooldown_delay_ticks_and_enforces_on_cooldown() {
    let mut session = setup_session();
    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));
    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let target_key = session
        .sim
        .world
        .get_by_dw_id(HOSTILE_NEAR_ID)
        .expect("target npc must exist");

    let (skill_id, expected_cooldown_ticks, expected_release_frame, expected_ankylose_frames) = (1
        ..=u16::MAX)
        .find_map(|id| {
            let def = session.sim.world.skills.get(id)?;
            if !matches!(def.skill_type % 100, -1..=2)
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
            {
                return None;
            }
            let row = session.sim.world.skills.combat_row(id)?;
            if row.horse_limit == 2 || (row.weapon_limit != -1 && (row.weapon_limit & 0x8000) == 0)
            {
                return None;
            }
            let fallback_cd = row
                .default_attribs
                .iter()
                .rev()
                .find(|(k, _)| k == "skill_cast_interval")
                .map(|(_, v)| *v)
                .unwrap_or(0);
            let resolved = session.sim.resolve_skill_level(id, 1);
            let (max_range, cooldown_ticks) = match resolved {
                Some(Ok(data)) => (
                    data.attr_value("skill_use_range").unwrap_or(row.use_range),
                    data.attr_value("skill_cast_interval")
                        .unwrap_or(fallback_cd),
                ),
                _ => (row.use_range, fallback_cd),
            };
            if max_range >= 0 && (5..=200).contains(&cooldown_ticks) {
                Some((
                    id,
                    cooldown_ticks,
                    row.burst_time.max(1) as u32,
                    row.ankylose_time.max(0) as u32,
                ))
            } else {
                None
            }
        })
        .expect("real skills.txt must contain an active skill with non-zero skill_cast_interval");

    session
        .sim
        .world
        .local_skills
        .apply_learned_level(skill_id, 1);
    let ground_target = CastTarget::GroundMps {
        x: ACTIVE_MPS.0,
        y: ACTIVE_MPS.1,
    };

    let decision = session.request_cast(skill_id, ground_target);
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected initial cast Admitted, got {decision:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);

    let cast = session
        .sim
        .world
        .get(local_key)
        .expect("local")
        .active_cast
        .expect("active_cast attached");
    assert_eq!(cast.cooldown_delay_ticks, expected_cooldown_ticks);
    assert_eq!(cast.release_frame, expected_release_frame);
    assert_eq!(
        cast.total_frames,
        expected_release_frame + expected_ankylose_frames
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();

    // Advance to release_frame -> emits CastReleaseEvent and records cooldown.
    for _ in 0..expected_release_frame {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    assert_eq!(session.sim.world.drain_cast_release_events().len(), 1);
    let local = session.sim.world.get(local_key).expect("local");
    if cast.total_frames > expected_release_frame {
        assert_eq!(local.doing, NpcDoing::Cast);
        assert!(local.active_cast.expect("still casting").released);
    } else {
        assert_eq!(local.doing, NpcDoing::Stand);
        assert_eq!(local.cur_frame, 0);
        assert_eq!(local.active_cast, None);
    }

    // Finish Cast -> Stand; cooldown remains active while cooldown_delay_ticks > ankylose_frames.
    for _ in expected_release_frame..cast.total_frames {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    assert_eq!(
        session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Stand
    );

    let re_cast = session.request_cast(skill_id, ground_target);
    let remaining = match re_cast {
        CastDecision::Rejected(CastRejection::OnCooldown { remaining_ticks }) => {
            assert!(remaining_ticks > 0);
            remaining_ticks
        }
        other => panic!("expected CastRejection::OnCooldown, got {other:?}"),
    };
    assert!(session.drain_outbound_packets().is_empty());

    if remaining > 1 {
        for _ in 0..(remaining - 1) {
            now += TICK_DURATION;
            let _ = session.update_simulated(TICK_DURATION, now, &camera);
        }
        assert_eq!(
            session.request_cast(skill_id, ground_target),
            CastDecision::Rejected(CastRejection::OnCooldown { remaining_ticks: 1 })
        );
        assert!(session.drain_outbound_packets().is_empty());
    }

    now += TICK_DURATION;
    let _ = session.update_simulated(TICK_DURATION, now, &camera);
    assert!(
        matches!(
            session.request_cast(skill_id, ground_target),
            CastDecision::Admitted(_)
        ),
        "expected cast Admitted once recorded cooldown elapsed"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);
    assert_eq!(
        session
            .sim
            .world
            .get(target_key)
            .expect("target entity")
            .life_percent,
        100
    );
}

#[test]
fn remote_s2c_attack_drives_stages_with_action_rate_and_guards() {
    let mut session = setup_session();
    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));
    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let remote_key = session
        .sim
        .world
        .get_by_dw_id(HOSTILE_NEAR_ID)
        .expect("remote npc must exist");

    let burst_time = session
        .sim
        .world
        .skills
        .combat_row(1)
        .map_or(17, |r| r.burst_time)
        .max(1);
    // 200% speed: wire byte 20 -> action_rate = 200 -> (burst_time * 100 / 200).max(1).
    let expected_release = (i64::from(burst_time) * 100 / 200).max(1) as u32;
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: HOSTILE_NEAR_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: LOCAL_PLAYER_ID as i32,
            param_z: (1 << 16) | 1,
            extra: 0,
            skill_params: Some((20 << 16, 0)),
        })
    ));

    let remote = session.sim.world.get(remote_key).expect("remote entity");
    assert_eq!(remote.doing, NpcDoing::Attack);
    let cast = remote.active_cast.expect("remote active_cast attached");
    let ankylose_time = session
        .sim
        .world
        .skills
        .combat_row(1)
        .map_or(0, |r| r.ankylose_time)
        .max(0);
    let expected_ankylose = if ankylose_time == 0 {
        0
    } else {
        (i64::from(ankylose_time) * 100 / 200).max(1) as u32
    };
    assert_eq!(cast.release_frame, expected_release);
    assert_eq!(cast.total_frames, expected_release + expected_ankylose);

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    for _ in 0..(expected_release - 1) {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
        assert!(session.sim.world.drain_cast_release_events().is_empty());
        assert_eq!(
            session.sim.world.get(remote_key).expect("remote").doing,
            NpcDoing::Attack
        );
    }

    now += TICK_DURATION;
    let _ = session.update_simulated(TICK_DURATION, now, &camera);
    assert_eq!(
        session.sim.world.drain_cast_release_events(),
        vec![CastReleaseEvent {
            caster_dw_id: HOSTILE_NEAR_ID,
            skill_id: 1,
            skill_level: 1,
            target: WireAttackTarget::EntityId(LOCAL_PLAYER_ID),
            tick: session.sim.loop_rate,
        }]
    );
    if cast.total_frames > expected_release {
        assert_eq!(
            session.sim.world.get(remote_key).expect("remote").doing,
            NpcDoing::Cast
        );
        for _ in expected_release..cast.total_frames {
            now += TICK_DURATION;
            let _ = session.update_simulated(TICK_DURATION, now, &camera);
        }
    }
    let remote = session.sim.world.get(remote_key).expect("remote");
    assert_eq!(remote.doing, NpcDoing::Stand);
    assert_eq!(remote.active_cast, None);
    assert_eq!(remote.life_percent, 100);
    assert_eq!(
        session
            .sim
            .world
            .get(local_key)
            .expect("local")
            .life_percent,
        100
    );
}

#[test]
fn request_cast_rejects_overlap_during_attack_or_hurt_without_queuing_packet() {
    let mut session = setup_session();
    session.sim.world.local_skills.apply_learned_level(1, 1);
    session.sim.world.local_skills.apply_learned_level(20, 1);

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));

    let decision = session.request_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(matches!(decision, CastDecision::Admitted(_)));
    assert_eq!(session.drain_outbound_packets().len(), 1);

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    now += TICK_DURATION;
    let _ = session.update_simulated(TICK_DURATION, now, &camera);

    let local_key = session.sim.world.local_player.expect("local");
    assert_eq!(
        session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Attack
    );

    let overlap_attack = session.request_cast(
        20,
        CastTarget::GroundMps {
            x: ACTIVE_MPS.0,
            y: ACTIVE_MPS.1,
        },
    );
    assert_eq!(
        overlap_attack,
        CastDecision::Rejected(CastRejection::ActorUnavailable)
    );
    assert!(session.drain_outbound_packets().is_empty());

    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: LOCAL_PLAYER_ID,
            cmd_kind: NpcCommandKind::Hurt,
            param_x: 0,
            param_y: 6,
            param_z: 0,
            extra: 0,
            skill_params: None,
        })
    ));
    assert_eq!(
        session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Hurt
    );

    let overlap_hurt = session.request_cast(
        20,
        CastTarget::GroundMps {
            x: ACTIVE_MPS.0,
            y: ACTIVE_MPS.1,
        },
    );
    assert_eq!(
        overlap_hurt,
        CastDecision::Rejected(CastRejection::ActorUnavailable)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn request_cast_records_immediate_cooldown_and_id_107_uses_burst_plus_zero_ankylose() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    assert!(feed_packet(
        &mut session.sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));

    let catalog = session.item_catalog().expect("item_catalog configured");
    let gloves = (1..=100u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 0,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("real VFS catalog must contain gloves (detail 0)");
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9101,
            gloves.genre,
            gloves.detail,
            gloves.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        )))
    ));

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));
    session.sim.world.local_skills.apply_learned_level(107, 1);

    let row_107 = session
        .sim
        .world
        .skills
        .combat_row(107)
        .expect("skill 107 must exist");
    assert_eq!(row_107.burst_time, 18);
    assert_eq!(row_107.ankylose_time, 0);

    let decision = session.request_cast(107, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected Admitted for ID=107, got {decision:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);

    let local_key = session.sim.world.local_player.expect("local");
    let cast = session
        .sim
        .world
        .get(local_key)
        .expect("local")
        .active_cast
        .expect("active_cast attached");
    assert_eq!(cast.release_frame, 18);
    assert_eq!(cast.total_frames, 18);

    // Cooldown must reflect action_offset = total_frames immediately on DoAttack entry.
    assert_eq!(
        session.sim.world.cooldowns.action_deadline(107),
        Some(session.sim.loop_rate + u64::from(cast.total_frames))
    );
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            107,
            session.sim.loop_rate,
            &session.sim.world.skill_mutex,
        ),
        u64::from(cast.total_frames)
            + u64::try_from(cast.cooldown_delay_ticks.max(0)).expect("non-negative delay")
    );
}

#[test]
fn nonzero_ankylose_skill_enters_cast_recovery_blocks_overlap_and_returns_to_stand() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    assert!(feed_packet(
        &mut session.sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));

    // Equip a detail = 9 weapon (WeaponLimit = 512) to cast non-leap Skill 330 (Type = 1, AnkyloseTime = 36).
    let catalog = session.item_catalog().expect("item_catalog configured");
    let weapon = (1..=200u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 9,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("real VFS catalog must contain a detail = 9 weapon");
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9102,
            weapon.genre,
            weapon.detail,
            weapon.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        )))
    ));

    session.sim.world.local_skills.apply_learned_level(330, 1);
    session.sim.world.local_skills.apply_learned_level(20, 1);

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));

    let def_330 = session
        .sim
        .world
        .skills
        .get(330)
        .expect("skill 330 def must exist");
    let row_330 = session
        .sim
        .world
        .skills
        .combat_row(330)
        .expect("skill 330 must exist");
    assert!(row_330.ankylose_time > 0);
    let burst_speed_pct = if row_330.burst_speed != 0 {
        row_330.burst_speed
    } else {
        100
    };
    let ankylose_speed_pct = if row_330.ankylose_speed != 0 {
        row_330.ankylose_speed
    } else {
        100
    };
    let expected_release = jx2_combat::compute_scaled_burst_or_ankylose(
        row_330.burst_time,
        def_330.skill_type,
        def_330.style1,
        false,
        burst_speed_pct,
        100,
        0,
    )
    .max(1) as u32;
    let ankylose_frames = jx2_combat::compute_scaled_burst_or_ankylose(
        row_330.ankylose_time.max(0),
        def_330.skill_type,
        def_330.style1,
        true,
        ankylose_speed_pct,
        100,
        0,
    )
    .max(0) as u32;

    let decision = session.request_cast(330, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected Admitted for ID=330, got {decision:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);
    let local_key = session.sim.world.local_player.expect("local");
    let cast = session
        .sim
        .world
        .get(local_key)
        .expect("local")
        .active_cast
        .expect("active_cast attached");
    assert_eq!(cast.release_frame, expected_release);
    assert_eq!(cast.total_frames, expected_release + ankylose_frames);

    assert_eq!(
        session.sim.world.cooldowns.action_deadline(330),
        Some(session.sim.loop_rate + u64::from(cast.total_frames))
    );
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            330,
            session.sim.loop_rate,
            &session.sim.world.skill_mutex,
        ),
        u64::from(cast.total_frames)
            + u64::try_from(cast.cooldown_delay_ticks.max(0)).expect("non-negative delay")
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    for _ in 0..expected_release {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    assert_eq!(session.sim.world.drain_cast_release_events().len(), 1);
    let local = session.sim.world.get(local_key).expect("local");
    assert_eq!(local.doing, NpcDoing::Cast);
    assert!(local.active_cast.expect("still in Cast recovery").released);

    // Overlapping cast during Cast recovery is rejected by FSM gate without queuing 0x23.
    let overlap_cast = session.request_cast(
        20,
        CastTarget::GroundMps {
            x: ACTIVE_MPS.0 + 128,
            y: ACTIVE_MPS.1,
        },
    );
    assert_eq!(
        overlap_cast,
        CastDecision::Rejected(CastRejection::ActorUnavailable)
    );
    assert!(session.drain_outbound_packets().is_empty());

    for _ in 0..ankylose_frames {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    let local = session.sim.world.get(local_key).expect("local");
    assert_eq!(local.doing, NpcDoing::Stand);
    assert_eq!(local.cur_frame, 0);
    assert_eq!(local.active_cast, None);
}

fn setup_luc_hop_110_session() -> GameSession {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    assert!(feed_packet(
        &mut session.sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));

    let catalog = session.item_catalog().expect("item_catalog configured");
    let gloves = (1..=100u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 0,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("real VFS catalog must contain gloves (detail 0)");
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9110,
            gloves.genre,
            gloves.detail,
            gloves.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        )))
    ));

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));
    session.sim.world.local_skills.apply_learned_level(110, 1);
    session
}

#[test]
fn luc_hop_110_with_cast_speed_emits_collision_sfx_before_tick9_death() {
    let mut session = setup_luc_hop_110_session();
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x42, 40)],
        })
    ));

    let decision = session.request_cast(110, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected Admitted for Skill 110, got {decision:?}"
    );

    let local_key = session.sim.world.local_player.expect("local");
    let local = session.sim.world.get(local_key).expect("local");
    assert_eq!(local.burst_speed_rate, 138);
    assert_eq!(
        local
            .active_cast
            .expect("active_cast attached")
            .release_frame,
        13
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    for _ in 0..8 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }

    let expected_sfx = "丐帮\\306_c(六合拳法).3e";
    assert!(
        session
            .sim
            .world
            .missiles
            .iter()
            .any(|(_, m)| m.def_id == 67 && m.phase == MissilePhase::Collision),
        "Missile 67 must collide on tick 8 at cast_speed = 40"
    );
    assert!(
        session
            .sim
            .world
            .skill_effects()
            .iter()
            .any(|fx| jx2_data::encoding::decode_text(&fx.raw_sfx_path) == expected_sfx),
        "expected {expected_sfx} in skill_effects on tick 8"
    );

    assert!(feed_session_packet(
        &mut session,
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
    for _ in 0..6 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    assert!(
        session
            .sim
            .world
            .skill_effects()
            .iter()
            .any(|fx| jx2_data::encoding::decode_text(&fx.raw_sfx_path) == expected_sfx),
        "expected {expected_sfx} to remain emitted through tick 14"
    );
}

#[test]
fn cast_speed_zero_keeps_unscaled_release_frame_and_wait_ticks() {
    let mut session = setup_luc_hop_110_session();

    let decision = session.request_cast(110, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected Admitted for Skill 110 at cast_speed = 0, got {decision:?}"
    );

    let local_key = session.sim.world.local_player.expect("local");
    let local = session.sim.world.get(local_key).expect("local");
    assert_eq!(local.burst_speed_rate, 100);
    assert_eq!(
        local
            .active_cast
            .expect("active_cast attached")
            .release_frame,
        18
    );

    let expected_sfx = "丐帮\\306_c(六合拳法).3e";
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    for _ in 0..8 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }

    assert!(
        session
            .sim
            .world
            .missiles
            .iter()
            .any(|(_, m)| m.def_id == 67 && m.phase == MissilePhase::Wait && m.wait_ticks == 11),
        "Missile 67 must still be in Wait (wait_ticks == 11) on tick 8 at cast_speed = 0"
    );
    assert!(
        !session
            .sim
            .world
            .skill_effects()
            .iter()
            .any(|fx| jx2_data::encoding::decode_text(&fx.raw_sfx_path) == expected_sfx),
        "306_c must not emit on tick 8 at cast_speed = 0"
    );

    assert!(feed_session_packet(
        &mut session,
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
    let mut saw_306_c = false;
    for _ in 0..6 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
        saw_306_c |= session
            .sim
            .world
            .skill_effects()
            .iter()
            .any(|fx| jx2_data::encoding::decode_text(&fx.raw_sfx_path) == expected_sfx);
    }
    assert!(
        !saw_306_c,
        "zero 306_c CollisionSFX effects must be emitted when target dies before tick 12"
    );
}

#[test]
fn empty_burst_time_left_click_skill_enforces_17_tick_cadence_and_blocks_rapid_clicks() {
    let mut session = setup_session();
    let skill_id = 483;
    let combat_row = session
        .sim
        .world
        .skills
        .combat_row(skill_id)
        .expect("starter skill 483 must exist in canonical skills.txt");
    assert_eq!(
        combat_row.burst_time, 0,
        "starter skill 483 must have empty/0 BurstTime in canonical skills.txt"
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(skill_id, 1);

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");

    // First cast at tick T: Admitted, emits 1 outbound packet, total_frames == 17 at attack_speed = 100.
    let entry_tick = session.sim.loop_rate;
    let decision = session.request_cast(skill_id, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected first cast Admitted, got {decision:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);
    let cast = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .active_cast
        .expect("active_cast attached");
    assert_eq!(cast.total_frames, 17);
    assert_eq!(
        session.sim.world.cooldowns.action_deadline(skill_id),
        Some(entry_tick + 17)
    );

    // Immediate repeated clicks at ticks T..T+16 must be rejected with exact OnCooldown remaining ticks and emit 0 packets.
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    for tick_offset in 0u64..17 {
        if tick_offset > 0 {
            now += TICK_DURATION;
            let _ = session.update_simulated(TICK_DURATION, now, &camera);
        }
        let repeat = session.request_cast(skill_id, CastTarget::Entity(HOSTILE_NEAR_ID));
        assert_eq!(
            repeat,
            CastDecision::Rejected(CastRejection::OnCooldown {
                remaining_ticks: 17 - tick_offset,
            }),
            "expected OnCooldown with remaining_ticks={} at tick offset {tick_offset}, got {repeat:?}",
            17 - tick_offset
        );
        assert_eq!(
            session.sim.world.cooldowns.action_deadline(skill_id),
            Some(entry_tick + 17),
            "cooldown deadline must remain entry_tick + 17 at tick offset {tick_offset}"
        );
        assert!(
            session.drain_outbound_packets().is_empty(),
            "expected 0 outbound packets on rejected cast at tick offset {tick_offset}"
        );
    }

    // Advance to tick T+17: animation and cooldown complete -> 2nd cast Admitted and emits 1 packet.
    now += TICK_DURATION;
    let _ = session.update_simulated(TICK_DURATION, now, &camera);
    let decision2 = session.request_cast(skill_id, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision2, CastDecision::Admitted(_)),
        "expected second cast Admitted at T+17, got {decision2:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);
}

#[test]
fn ankylose_boundary_blocks_recast_after_release_frame_until_total_frames() {
    let mut session = setup_session();
    let skill_id = 9001;
    session.sim.world.skills = jx2_world::SkillTable::parse(
        b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tBurstTime\tAnkyloseTime\tCastInLeftKey\n\
          9001\tAnkyloseFixture\t1\t10\t10\t10\t8\t1\n",
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(skill_id, 1);

    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, ACTIVE_MPS, 0, 2)
    ));

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");

    let entry_tick = session.sim.loop_rate;
    let decision = session.request_cast(skill_id, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected Admitted for fixture skill, got {decision:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);

    let cast = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .active_cast
        .expect("active_cast attached");
    assert_eq!(cast.release_frame, 10);
    assert_eq!(cast.total_frames, 18);
    assert_eq!(
        session.sim.world.cooldowns.action_deadline(skill_id),
        Some(entry_tick + 18)
    );

    // Step past release_frame (tick 10) and verify cooldown deadline is NOT shortened:
    // casts at T+11..T+17 remain blocked by OnCooldown until T+18.
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    for tick_offset in 1u64..=17 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
        if tick_offset >= 11 {
            let blocked = session.request_cast(skill_id, CastTarget::Entity(HOSTILE_NEAR_ID));
            assert_eq!(
                blocked,
                CastDecision::Rejected(CastRejection::OnCooldown {
                    remaining_ticks: 18 - tick_offset,
                }),
                "expected OnCooldown with remaining_ticks={} during ankylose at T+{tick_offset}, got {blocked:?}",
                18 - tick_offset
            );
            assert_eq!(
                session.sim.world.cooldowns.action_deadline(skill_id),
                Some(entry_tick + 18),
                "release frame must not shorten cooldown deadline at T+{tick_offset}"
            );
            assert!(session.drain_outbound_packets().is_empty());
        }
    }

    // At T+18, full release_frame + scaled_ankylose has elapsed -> cast Admitted.
    now += TICK_DURATION;
    let _ = session.update_simulated(TICK_DURATION, now, &camera);
    let decision2 = session.request_cast(skill_id, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision2, CastDecision::Admitted(_)),
        "expected cast Admitted at T+18, got {decision2:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);
}

#[test]
fn combat_row_negative_and_positive_burst_speed_scale_active_cast_frames() {
    let mut session = setup_session();
    session.sim.world.skills = jx2_world::SkillTable::parse(
        b"ID\tName\tType\tStyle1\tTargetType\tUseRange\tBurstTime\tBurstSpeed\tMaxLevel\tMaxExpandLevel\tCastInCity\n\
          30235\tRush30235\t20\t2\t1\t600\t54\t-100\t10\t10\t1\n\
          993\tFollow993\t1\t2\t1\t96\t18\t200\t10\t10\t1\n",
    );
    session.sim.world.local_skills.apply_learned_level(30235, 1);
    session.sim.world.local_skills.apply_learned_level(993, 1);

    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, ACTIVE_MPS, 0, 2)
    ));

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    session
        .sim
        .world
        .get_mut(local_key)
        .expect("local entity")
        .stat_sync
        .combat_attrs
        .cast_speed = 50;

    // 1. Skill 30235 with BurstSpeed = -100 ignores cast_speed = 50 -> total_frames = 54.
    let d1 = session.request_cast(30235, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(matches!(d1, CastDecision::Admitted(_)), "got {d1:?}");
    let cast1 = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .active_cast
        .expect("active_cast 30235");
    assert_eq!(cast1.total_frames, 54);
    assert_eq!(
        session.sim.world.get(local_key).unwrap().burst_speed_rate,
        100
    );

    // Clear active cast and reset cast_speed = 0 for skill 993 (BurstSpeed = 200).
    let mut now = Instant::now();
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    for _ in 0..56 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    session
        .sim
        .world
        .get_mut(local_key)
        .expect("local entity")
        .stat_sync
        .combat_attrs
        .cast_speed = 0;

    let d2 = session.request_cast(993, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(matches!(d2, CastDecision::Admitted(_)), "got {d2:?}");
    let entity = session.sim.world.get(local_key).expect("local entity");
    let cast2 = entity.active_cast.expect("active_cast 993");
    assert_eq!(cast2.total_frames, 9);
    assert_eq!(entity.burst_speed_rate, 200);
}

fn setup_real_30235_session() -> GameSession {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-22-99: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        .chain(["script.pak"])
    {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-22-99: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-22-99: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    assert!(feed_packet(
        &mut session.sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    session.sim.world.local_skills.apply_learned_level(30235, 1);

    let catalog = session.item_catalog().expect("item_catalog configured");
    let gloves = (1..=100u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 0,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("real VFS catalog must contain gloves (detail 0)");
    let mut weapon = S2cItemSync::new(
        9300,
        gloves.genre,
        gloves.detail,
        gloves.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_EQUIP, 0, 2),
    );
    weapon.max_durability = 100;
    weapon.cur_durability = 100;
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::ItemSync(Box::new(weapon))
    ));
    session
}

#[test]
fn local_type20_rush_records_zero_action_offset_cooldown_and_advances_toward_target() {
    let mut session = setup_real_30235_session();

    let target_mps = (ACTIVE_MPS.0 + 560, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, target_mps, 0, 2)
    ));
    let _ = session.drain_outbound_packets();

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let start_tick = session.sim.loop_rate;
    let decision = session.request_cast(30235, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "got {decision:?}"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);

    let local = session.sim.world.get(local_key).expect("local entity");
    let cast = local.active_cast.expect("active_cast attached");
    assert_eq!(cast.release_frame, 54);
    assert_eq!(cast.total_frames, 54);
    assert_eq!(
        local.rush,
        Some(jx2_world::RushState {
            speed_mps_per_tick: 100,
            allow_pass_target: false,
            target_mps,
        })
    );
    // Entry cooldown uses action_offset = 0 (deadline = start_tick + 216, not start_tick + 270).
    assert_eq!(
        session.sim.world.cooldowns.action_deadline(30235),
        Some(start_tick)
    );
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            30235,
            start_tick,
            &session.sim.world.skill_mutex
        ),
        216
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    let mut released_at = None;
    for step in 1u64..=6 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
        if !session.sim.world.drain_cast_release_events().is_empty() {
            released_at = Some(start_tick + step);
            break;
        }
    }
    let arrived_tick = released_at.expect("30235 rush must reach target and release by tick +6");
    let local = session.sim.world.get(local_key).expect("local entity");
    let final_pos = local.mps_pos();
    let dist = ((i64::from(final_pos.x - target_mps.0).pow(2)
        + i64::from(final_pos.y - target_mps.1).pow(2)) as f64)
        .sqrt();
    assert!(dist < 64.0, "expected final dist < 64, got {dist}");
    assert_eq!(local.rush, None);
    // Real PAK 30235 chains immediately into FollowingSkillID = 993 on arrival.
    assert_eq!(local.doing, NpcDoing::Attack);
    assert_eq!(local.active_cast.map(|c| c.skill_id), Some(993));
    assert_eq!(
        session.sim.world.cooldowns.action_deadline(30235),
        Some(arrived_tick)
    );
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            30235,
            arrived_tick,
            &session.sim.world.skill_mutex
        ),
        216
    );
    for _ in 0..9 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    assert_eq!(
        session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Stand
    );
}

#[test]
fn local_type20_30235_right_click_chains_993_with_zero_extra_c2s_vfx_and_missiles() {
    let mut session = setup_real_30235_session();
    let target_mps = (ACTIVE_MPS.0 + 560, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, target_mps, 0, 2)
    ));
    let _ = session.drain_outbound_packets();

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let decision = session.request_cast(30235, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "got {decision:?}"
    );
    let outbound = session.drain_outbound_packets();
    assert_eq!(
        outbound.len(),
        1,
        "expected exactly 1 C2S attack packet for 30235"
    );
    match &outbound[0] {
        jx2_protocol::ClientPacket::NpcCommandSync(pkt) => {
            assert_eq!(
                *pkt,
                jx2_protocol::npc::C2sNpcCommandSync::attack(
                    30235,
                    1,
                    WireAttackTarget::EntityId(HOSTILE_NEAR_ID),
                    0,
                    0,
                )
            );
        }
        other => panic!("expected NpcCommandSync packet, got {other:?}"),
    }

    let expected_dir = session.sim.world.get(local_key).expect("local").dir;
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    let mut chained = false;
    for _ in 1u64..=6 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
        assert!(
            session.drain_outbound_packets().is_empty(),
            "chaining must emit 0 extra C2S packets"
        );
        let events = session.sim.world.drain_cast_release_events();
        if !events.is_empty() {
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].skill_id, 30235);
            chained = true;
            break;
        }
    }
    assert!(
        chained,
        "30235 rush must reach target and chain 993 within 6 ticks"
    );

    let local = session.sim.world.get(local_key).expect("local entity");
    let final_pos = local.mps_pos();
    let dist = ((i64::from(final_pos.x - target_mps.0).pow(2)
        + i64::from(final_pos.y - target_mps.1).pow(2)) as f64)
        .sqrt();
    assert!(dist < 64.0, "expected rush arrival < 64 MPS, got {dist}");
    assert_eq!(local.doing, NpcDoing::Attack);
    assert_eq!(local.last_skill_id, 993);
    assert_eq!(local.burst_speed_rate, 200);
    assert_eq!(local.total_frames, 9);
    assert_eq!(local.dir, expected_dir);
    assert_eq!(local.rush, None);
    let cast = local.active_cast.expect("993 active_cast");
    assert_eq!(cast.skill_id, 993);
    assert_eq!(cast.chain_depth, 1);

    let count_993_vfx = |world: &jx2_world::WorldState| {
        world
            .skill_effects()
            .iter()
            .filter(|fx| {
                jx2_data::encoding::decode_text(&fx.raw_sfx_path) == "秘籍\\mj007_a(混沌五岳拳).3e"
            })
            .count()
    };
    assert_eq!(count_993_vfx(&session.sim.world), 1);
    let missiles_993: Vec<_> = session
        .sim
        .world
        .missiles
        .iter()
        .filter(|(_, m)| m.skill_id == 993 && m.def_id == 105)
        .collect();
    assert_eq!(
        missiles_993.len(),
        5,
        "993 must spawn 5 MissleID=105 missiles"
    );

    for _ in 1..=8 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
        assert!(session.drain_outbound_packets().is_empty());
        assert_eq!(count_993_vfx(&session.sim.world), 1);
    }

    now += TICK_DURATION;
    let _ = session.update_simulated(TICK_DURATION, now, &camera);
    assert!(session.drain_outbound_packets().is_empty());
    let release_993 = session.sim.world.drain_cast_release_events();
    assert_eq!(release_993.len(), 1);
    assert_eq!(release_993[0].skill_id, 993);
    let local = session.sim.world.get(local_key).expect("local");
    assert_eq!(local.doing, NpcDoing::Stand);
    assert_eq!(local.active_cast, None);
}
