//! `TASK-13-05-02`: Integration tests for `GameSession::check_cast` against live
//! `WorldState` entities, relation evaluation, learned skills, and `CombatCooldowns`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::{AdmittedCast, CastDecision, CastRejection, CastTarget};
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const OTHER_PLAYER_ID: u32 = 0x1002;
const HOSTILE_NEAR_ID: u32 = 0x2001;
const HOSTILE_FAR_ID: u32 = 0x2002;
const FRIENDLY_NPC_ID: u32 = 0x3001;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-13-05-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-13-05-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-13-05-02: cannot open {pak_name}: {e}"));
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
fn cast_admission_reads_live_target_relation_range_and_cooldown() {
    let mut session = setup_session();

    // Skill 1 is standard normal attack in skills.txt (skill_type = -1, MaxExpandLevel >= 1).
    // Skill 24 is a real active skill in skills.txt; verify unlearned reports SkillNotLearned.
    assert_eq!(
        session.check_cast(
            24,
            CastTarget::GroundMps {
                x: ACTIVE_MPS.0,
                y: ACTIVE_MPS.1,
            }
        ),
        CastDecision::Rejected(CastRejection::SkillNotLearned)
    );

    session.sim.world.local_skills.apply_learned_level(1, 1);

    let max_range_mps = session
        .sim
        .resolve_skill_level(1, 1)
        .and_then(Result::ok)
        .and_then(|d| d.attr_value("skill_use_range"))
        .unwrap_or_else(|| {
            session
                .sim
                .world
                .skills
                .combat_row(1)
                .map_or(0, |r| r.use_range)
        });
    assert!(
        max_range_mps > 0,
        "skill 1 must resolve positive use range, got {max_range_mps}"
    );

    // Spawn hostile NPC inside range, hostile NPC outside range, and friendly NPC inside range.
    let near_pos = (ACTIVE_MPS.0 + max_range_mps.min(32), ACTIVE_MPS.1);
    let far_pos = (ACTIVE_MPS.0 + max_range_mps + 100, ACTIVE_MPS.1);
    let friendly_pos = (ACTIVE_MPS.0, ACTIVE_MPS.1 + 16);

    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_FAR_ID, far_pos, 0, 2)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(FRIENDLY_NPC_ID, friendly_pos, 6, 0)
    ));

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let initial_doing = session.sim.world.get(local_key).expect("actor").doing;
    let initial_mps = session.sim.world.get(local_key).expect("actor").mps_pos();

    // 1. TargetNotFound for missing dw_id.
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(0xDEAD_BEEF)),
        CastDecision::Rejected(CastRejection::TargetNotFound)
    );

    // 2. DisallowedRelation for friendly NPC and self-target.
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(FRIENDLY_NPC_ID)),
        CastDecision::Rejected(CastRejection::DisallowedRelation)
    );
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(LOCAL_PLAYER_ID)),
        CastDecision::Rejected(CastRejection::DisallowedRelation)
    );

    // 3. OutOfRange for far hostile NPC and far ground point.
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_FAR_ID)),
        CastDecision::Rejected(CastRejection::OutOfRange {
            distance_mps: max_range_mps + 100,
            max_range_mps,
        })
    );
    assert_eq!(
        session.check_cast(
            1,
            CastTarget::GroundMps {
                x: far_pos.0,
                y: far_pos.1,
            }
        ),
        CastDecision::Rejected(CastRejection::OutOfRange {
            distance_mps: max_range_mps + 100,
            max_range_mps,
        })
    );

    // 4. OnCooldown when active cooldown covers current sim.loop_rate.
    let now_tick = session.sim.loop_rate;
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(1, now_tick, 0, 10, 0, 0);
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::OnCooldown {
            remaining_ticks: 10,
        })
    );

    // Zero outbound packets and unchanged actor state across all rejections.
    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(
        session.sim.world.get(local_key).expect("actor").doing,
        initial_doing
    );
    assert_eq!(
        session.sim.world.get(local_key).expect("actor").mps_pos(),
        initial_mps
    );

    // 5. Admitted once cooldown expires (entity and ground).
    session.sim.loop_rate = now_tick + 10;
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 1,
            skill_level: 1,
            target: CastTarget::Entity(HOSTILE_NEAR_ID),
            distance_mps: max_range_mps.min(32),
        })
    );
    assert_eq!(
        session.check_cast(
            1,
            CastTarget::GroundMps {
                x: near_pos.0,
                y: near_pos.1,
            }
        ),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 1,
            skill_level: 1,
            target: CastTarget::GroundMps {
                x: near_pos.0,
                y: near_pos.1,
            },
            distance_mps: max_range_mps.min(32),
        })
    );

    // 6. UnsupportedSkillStyle for real passive skill ID 21 (Type == 3).
    let passive_def = session
        .sim
        .world
        .skills
        .get(21)
        .expect("real skills.txt must define skill 21");
    assert_eq!(passive_def.skill_type % 100, 3);
    session.sim.world.local_skills.apply_learned_level(21, 1);
    assert_eq!(
        session.check_cast(
            21,
            CastTarget::GroundMps {
                x: ACTIVE_MPS.0,
                y: ACTIVE_MPS.1,
            }
        ),
        CastDecision::Rejected(CastRejection::UnsupportedSkillStyle)
    );

    // 7. InvalidLevel when learned base_level exceeds u8::MAX (not clamped to 255).
    session.sim.world.local_skills.apply_learned_level(1, 256);
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::InvalidLevel)
    );
    session.sim.world.local_skills.apply_learned_level(1, 1);

    // 8. Dead entity target returns TargetNotFound (Death and Corpse).
    let near_key = session
        .sim
        .world
        .get_by_dw_id(HOSTILE_NEAR_ID)
        .expect("near hostile entity");
    session.sim.world.get_mut(near_key).expect("near").doing = NpcDoing::Death;
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::TargetNotFound)
    );
    session.sim.world.get_mut(near_key).expect("near").doing = NpcDoing::Corpse;
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::TargetNotFound)
    );
    session.sim.world.get_mut(near_key).expect("near").doing = NpcDoing::Stand;

    // 9. Dead actor returns ActorUnavailable (Death and Corpse).
    session.sim.world.get_mut(local_key).expect("actor").doing = NpcDoing::Death;
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::ActorUnavailable)
    );
    session.sim.world.get_mut(local_key).expect("actor").doing = NpcDoing::Corpse;
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::ActorUnavailable)
    );
    session.sim.world.get_mut(local_key).expect("actor").doing = NpcDoing::Stand;

    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(
        session.sim.world.get(local_key).expect("actor").doing,
        NpcDoing::Stand
    );
}

#[test]
fn world_from_vfs_loads_skill_mutex_and_rejects_linked_cooldown() {
    let mut session = setup_session();

    // Find a real active combat skill from skills.txt that has at least one [SkillCDShare] link
    // loaded from \settings\skill\skill_mutex.ini via WorldState::from_vfs.
    let (primary_id, linked_id) = (1..=u16::MAX)
        .find_map(|id| {
            let def = session.sim.world.skills.get(id)?;
            if !matches!(def.skill_type % 100, -1..=2)
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
            {
                return None;
            }
            let linked = session.sim.world.skill_mutex.linked_cd_skills(id);
            linked.first().map(|&first_linked| (id, first_linked))
        })
        .expect("real VFS must load at least one [SkillCDShare] link for an active combat skill");

    session
        .sim
        .world
        .local_skills
        .apply_learned_level(primary_id, 1);

    // Before recording cooldown on the linked skill, ground cast at actor's own MPS is admitted.
    let ground_self = CastTarget::GroundMps {
        x: ACTIVE_MPS.0,
        y: ACTIVE_MPS.1,
    };
    assert_eq!(
        session.check_cast(primary_id, ground_self),
        CastDecision::Admitted(AdmittedCast {
            skill_id: primary_id,
            skill_level: 1,
            target: ground_self,
            distance_mps: 0,
        })
    );

    // Record cooldown on the linked skill (not primary_id) and confirm check_cast rejects primary_id.
    let now_tick = session.sim.loop_rate;
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(linked_id, now_tick, 0, 12, 0, 0);
    assert_eq!(
        session.check_cast(primary_id, ground_self),
        CastDecision::Rejected(CastRejection::OnCooldown {
            remaining_ticks: 12,
        })
    );
}

#[test]
fn world_cooldowns_clear_on_local_player_reset_boundaries() {
    let mut session = setup_session();
    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    session.sim.world.local_skills.apply_learned_level(1, 1);
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(1, 0, 0, 20, 0, 0);
    assert_eq!(
        session
            .sim
            .world
            .cooldowns
            .remaining_ticks(1, 0, &session.sim.world.skill_mutex),
        20
    );

    // Same-owner detach (clear_team = false) and bind_local_player_counterpart retains cooldowns and local_skills.
    session.sim.world.unbind_local_player_counterpart(false);
    assert!(session
        .sim
        .world
        .bind_local_player_counterpart(local_key, LOCAL_PLAYER_ID));
    assert_eq!(session.sim.world.local_skills.base_level(1), Some(1));
    assert_eq!(
        session
            .sim
            .world
            .cooldowns
            .remaining_ticks(1, 0, &session.sim.world.skill_mutex),
        20
    );

    // Different-owner bind_local_player_counterpart clears cooldowns and local_skills.
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(OTHER_PLAYER_ID, ACTIVE_MPS, 1, 1)
    ));
    let other_key = session
        .sim
        .world
        .get_by_dw_id(OTHER_PLAYER_ID)
        .expect("other player");
    session.sim.world.unbind_local_player_counterpart(false);
    assert!(session
        .sim
        .world
        .bind_local_player_counterpart(other_key, OTHER_PLAYER_ID));
    assert_eq!(session.sim.world.local_skills.base_level(1), None);
    assert_eq!(
        session
            .sim
            .world
            .cooldowns
            .remaining_ticks(1, 0, &session.sim.world.skill_mutex),
        0
    );

    // Unbinding with clear_team = true clears cooldowns.
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(1, 0, 0, 20, 0, 0);
    session.sim.world.unbind_local_player_counterpart(true);
    assert_eq!(
        session
            .sim
            .world
            .cooldowns
            .remaining_ticks(1, 0, &session.sim.world.skill_mutex),
        0
    );

    // Switching local player identity via set_local_player clears cooldowns.
    assert!(feed_packet(
        &mut session.sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(1, 0, 0, 15, 0, 0);
    assert!(session.sim.world.set_local_player(other_key));
    assert_eq!(
        session
            .sim
            .world
            .cooldowns
            .remaining_ticks(1, 0, &session.sim.world.skill_mutex),
        0
    );

    // Removing the local player clears cooldowns.
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(1, 0, 0, 12, 0, 0);
    session.sim.world.remove_entity(other_key);
    assert_eq!(
        session
            .sim
            .world
            .cooldowns
            .remaining_ticks(1, 0, &session.sim.world.skill_mutex),
        0
    );
}
