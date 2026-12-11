//! Seam tests for local Khinh công (`skill_id = 20`) leap dispatch in `GameSession::request_cast`
//! (`TASK-22-62B`).

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use jx2_app::game_loop::TICK_DURATION;
use jx2_app::GameSession;
use jx2_combat::{CastDecision, CastRejection, CastTarget};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, ProtocolDispatcher, S2cSyncWorld, ServerPacket, WireAttackTarget,
};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, SkillTable, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const KHINH_CONG_SKILL_ID: u16 = 20;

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
        name: "LeapHero".to_string(),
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
fn local_khinh_cong_leap_advances_three_phases_and_emits_ground_mps_c2s() {
    let mut session = setup_session();
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(KHINH_CONG_SKILL_ID, 1);

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let target_mps = (ACTIVE_MPS.0 + 300, ACTIVE_MPS.1);

    let decision = session.request_cast(
        KHINH_CONG_SKILL_ID,
        CastTarget::GroundMps {
            x: target_mps.0,
            y: target_mps.1,
        },
    );
    assert!(
        matches!(decision, CastDecision::Admitted(admitted) if admitted.skill_id == KHINH_CONG_SKILL_ID),
        "expected Skill 20 GroundMps cast to be admitted, got {decision:?}"
    );

    // Outbound C2S 0x23 must carry Skill 20 GroundMps target.
    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound.len(), 1, "expected exactly one outbound C2S 0x23");
    let decoded = match &outbound[0] {
        ClientPacket::NpcCommandSync(cmd) => {
            cmd.decode_attack().expect("C2S 0x23 must decode as attack")
        }
        other => panic!("expected ClientPacket::NpcCommandSync, got {other:?}"),
    };
    assert_eq!(decoded.skill_id, KHINH_CONG_SKILL_ID);
    assert_eq!(decoded.skill_level, 1);
    assert_eq!(
        decoded.target,
        WireAttackTarget::GroundMps {
            x: target_mps.0,
            y: target_mps.1,
        }
    );

    // Entry state: Special1 with active leap & active_cast; skill_type == 7 defers cooldown until Special3 completes.
    let initial = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(initial.doing, NpcDoing::Special1);
    assert!(initial.leap.is_some());
    assert!(initial.active_cast.is_some());
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            KHINH_CONG_SKILL_ID,
            session.sim.loop_rate,
            &session.sim.world.skill_mutex,
        ),
        0,
        "skill_type == 7 cooldown must not start before Special3 completes"
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();
    let mut visited_phases = vec![NpcDoing::Special1];
    let mut prev_x = ACTIVE_MPS.0;
    let mut moved_ticks = 0u32;

    for _ in 0..40 {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
        let entity = session.sim.world.get(local_key).expect("local entity");
        let cur_x = entity.mps_pos().x;
        assert!(
            cur_x >= prev_x && cur_x <= target_mps.0,
            "local player x must advance monotonically toward target: prev={prev_x}, cur={cur_x}, target={}",
            target_mps.0
        );
        if cur_x > prev_x {
            moved_ticks += 1;
        }
        prev_x = cur_x;

        if visited_phases.last().copied() != Some(entity.doing) {
            visited_phases.push(entity.doing);
        }
        if entity.doing == NpcDoing::Stand {
            break;
        }
    }

    assert_eq!(
        visited_phases,
        vec![
            NpcDoing::Special1,
            NpcDoing::Special2,
            NpcDoing::Special3,
            NpcDoing::Stand,
        ],
        "Khinh công must step through Special1 -> Special2 -> Special3 -> Stand"
    );
    assert!(
        moved_ticks >= 6,
        "expected smooth multi-tick horizontal advancement, got {moved_ticks} moving ticks"
    );

    let final_e = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(final_e.doing, NpcDoing::Stand);
    assert!(final_e.leap.is_none());
    assert!(final_e.active_cast.is_none());
    assert_eq!((final_e.mps_pos().x, final_e.mps_pos().y), target_mps);
    assert!(
        session.sim.world.cooldowns.remaining_ticks(
            KHINH_CONG_SKILL_ID,
            session.sim.loop_rate,
            &session.sim.world.skill_mutex,
        ) > 0,
        "skill_type == 7 cooldown must start upon Special3 completion"
    );
}

#[test]
fn leap_with_nonpositive_burst_speed_is_rejected_without_emitting_c2s() {
    let mut session = setup_session();
    let tsv = concat!(
        "ID\tName\tType\tTargetType\tUseRange\tBurstTime\tBurstSpeed\tAnkyloseTime\tAnkyloseSpeed\tDefaultAttrib1\tDefaultValue1\n",
        "20\tZeroSpeedLeap\t7\t1\t600\t8\t0\t8\t20\tskill_cast_interval\t9\n",
    );
    session.sim.world.skills = SkillTable::parse(tsv.as_bytes());
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(KHINH_CONG_SKILL_ID, 1);

    let decision = session.request_cast(
        KHINH_CONG_SKILL_ID,
        CastTarget::GroundMps {
            x: ACTIVE_MPS.0 + 200,
            y: ACTIVE_MPS.1,
        },
    );
    assert_eq!(
        decision,
        CastDecision::Rejected(CastRejection::ActorUnavailable)
    );
    assert!(
        session.drain_outbound_packets().is_empty(),
        "rejected leap must not emit C2S 0x23"
    );

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let local = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(local.doing, NpcDoing::Stand);
    assert!(local.leap.is_none());
    assert!(local.active_cast.is_none());
}
