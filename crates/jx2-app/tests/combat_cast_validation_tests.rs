//! `TASK-13-05-02`: Integration tests for `GameSession::check_cast` against live
//! `WorldState` entities, relation evaluation, learned skills, and `CombatCooldowns`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::{AdmittedCast, CastDecision, CastRejection, CastTarget, SkillTable};
use jx2_item::{default_profile_rooms, EquipmentSlot, ROOM_EQUIP};
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcTagValueSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemRemove, S2cItemSync, S2cSyncWorld,
    ServerPacket, WireAttackTarget,
};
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
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        .chain(["script.pak"])
    {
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

    // 3. OutOfRange for far hostile NPC; far ground point clamps along the ray.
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
        CastDecision::Admitted(AdmittedCast {
            skill_id: 1,
            skill_level: 1,
            target: CastTarget::GroundMps {
                x: ACTIVE_MPS.0 + max_range_mps,
                y: ACTIVE_MPS.1,
            },
            distance_mps: max_range_mps,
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
            let row = session.sim.world.skills.combat_row(id)?;
            if !matches!(def.skill_type % 100, -1..=2)
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
                || row.horse_limit == 2
                || (row.weapon_limit != -1 && (row.weapon_limit & 0x8000) == 0)
                || (row.target_type == 0 && (row.valid_object & 0x2) == 0)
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
    let primary_row = session.sim.world.skills.combat_row(primary_id).unwrap();
    let expected_target = if primary_row.target_type == 0 && (primary_row.valid_object & 0x2) != 0 {
        CastTarget::Entity(LOCAL_PLAYER_ID)
    } else {
        ground_self
    };
    assert_eq!(
        session.check_cast(primary_id, ground_self),
        CastDecision::Admitted(AdmittedCast {
            skill_id: primary_id,
            skill_level: 1,
            target: expected_target,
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

fn feed_session_packet(session: &mut GameSession, packet: &ServerPacket) {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(session.feed_network_frame(&bytes));
}

fn setup_session_with_items(camp: u8) -> GameSession {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    session
        .configure_items(
            &vfs,
            &default_profile_rooms(),
            &[EquipmentSlot::new(2), EquipmentSlot::new(0xa)],
        )
        .expect("configure_items must succeed");
    feed_session_packet(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    let mut player_pkt = match local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS) {
        ServerPacket::PlayerNormalSync(p) => *p,
        _ => unreachable!(),
    };
    player_pkt.camp = camp;
    feed_session_packet(
        &mut session,
        &ServerPacket::PlayerNormalSync(Box::new(player_pkt)),
    );
    let _ = session.drain_outbound_packets();
    session
}

fn equip_item_with_durability(
    session: &mut GameSession,
    item_id: u32,
    detail: u8,
    particular: u16,
    slot: u8,
    cur_durability: u16,
) {
    let mut pkt = S2cItemSync::new(
        item_id,
        0,
        detail,
        particular,
        1,
        0,
        ItemGridCoord::new(ROOM_EQUIP, 0, slot),
    );
    pkt.max_durability = 100;
    pkt.cur_durability = cur_durability;
    feed_session_packet(session, &ServerPacket::ItemSync(Box::new(pkt)));
}

fn clear_equip_slot(session: &mut GameSession, slot: u8) {
    let equipped_id = session
        .equipment_view()
        .and_then(|view| view.equipped(EquipmentSlot::new(slot)))
        .map(|placed| placed.item.id);
    if let Some(item_id) = equipped_id {
        feed_session_packet(
            session,
            &ServerPacket::ItemRemove(S2cItemRemove { item_id }),
        );
    }
}

fn equip_weapon_for_limit(session: &mut GameSession, weapon_limit: i32, item_id: u32) {
    clear_equip_slot(session, 2);
    if weapon_limit != -1 && (weapon_limit & 0x8000) == 0 {
        let dt = (0u8..31)
            .filter(|&d| d != 15)
            .find(|&d| (weapon_limit & (1i32 << d)) != 0)
            .expect("weapon_limit must have a valid matching weapon detail type");
        equip_item_with_durability(session, item_id, dt, 1, 2, 100);
    }
}

#[test]
fn mounted_horse_limit_and_warhorse_gates_block_swing_and_c2s_0x23() {
    // Camp 16 -> Yang Family (faction 6) so col17=6 warhorse qualifies alongside col17=20.
    let mut session = setup_session_with_items(16);
    session.sim.world.local_skills.apply_learned_level(1, 1);
    feed_session_packet(
        &mut session,
        &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 16, ACTIVE_MPS.1), 0, 2),
    );
    let _ = session.drain_outbound_packets();

    let local_key = session.sim.world.local_player.expect("local player");

    // Mount via S2C 0x34 tag 0x1e (0x0008 = riding) with a regular horse (particular 1 -> kind 0).
    equip_item_with_durability(&mut session, 8001, 105, 1, 0xa, 100);
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1e, 0x0008)],
        }),
    );
    assert!(
        session
            .sim
            .world
            .get(local_key)
            .unwrap()
            .equipment
            .is_riding
    );

    // Skill 1 has HorseLimit=1 -> ForbiddenOnHorse, no NpcDoing::Attack, no C2S 0x23.
    assert_eq!(
        session.request_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::ForbiddenOnHorse)
    );
    assert_eq!(
        session.sim.world.get(local_key).unwrap().doing,
        NpcDoing::Stand
    );
    assert!(session.drain_outbound_packets().is_empty());

    // Find a real HorseLimit=0 skill and a real HorseLimit=2 skill (both unarmed-capable or with matching weapon).
    let limit0_id = (1..=u16::MAX)
        .find_map(|id| {
            let def = session.sim.world.skills.get(id)?;
            let row = session.sim.world.skills.combat_row(id)?;
            if !matches!(def.skill_type % 100, -1..=2)
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
                || row.horse_limit != 0
                || (row.weapon_limit != -1 && (row.weapon_limit & 0x8000) == 0)
            {
                return None;
            }
            let data = session.sim.resolve_skill_level(id, 1)?.ok()?;
            (data.cost_mana() == 0
                && data.attr_value("cost_mana_percent").unwrap_or(0) == 0
                && data.attr_value("cost_life_point").unwrap_or(0) == 0
                && data.attr_value("cost_life_percent").unwrap_or(0) == 0
                && data.attr_value("cost_stamina_point").unwrap_or(0) == 0)
                .then_some(id)
        })
        .expect("real skills.txt must have an active HorseLimit=0 skill");
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(limit0_id, 1);
    let ground_self = CastTarget::GroundMps {
        x: ACTIVE_MPS.0,
        y: ACTIVE_MPS.1,
    };

    // Regular horse mounted -> HorseLimit=0 rejects with RequiresWarhorse.
    assert_eq!(
        session.check_cast(limit0_id, ground_self),
        CastDecision::Rejected(CastRejection::RequiresWarhorse)
    );

    // Find a real HorseLimit=2 skill.
    let (limit2_id, limit2_wl) = (1..=u16::MAX)
        .find_map(|id| {
            let def = session.sim.world.skills.get(id)?;
            let row = session.sim.world.skills.combat_row(id)?;
            if !matches!(def.skill_type % 100, -1..=2)
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
                || row.horse_limit != 2
            {
                return None;
            }
            let data = session.sim.resolve_skill_level(id, 1)?.ok()?;
            (data.cost_mana() == 0
                && data.attr_value("cost_mana_percent").unwrap_or(0) == 0
                && data.attr_value("cost_life_point").unwrap_or(0) == 0
                && data.attr_value("cost_life_percent").unwrap_or(0) == 0
                && data.attr_value("cost_stamina_point").unwrap_or(0) == 0)
                .then_some((id, row.weapon_limit))
        })
        .expect("real skills.txt must have an active HorseLimit=2 skill");
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(limit2_id, 1);
    if limit2_wl != -1 && (limit2_wl & 0x8000) == 0 {
        let dt = (0u8..15)
            .find(|&d| (limit2_wl & (1i32 << d)) != 0)
            .expect("matching weapon");
        equip_item_with_durability(&mut session, 8002, dt, 1, 2, 100);
    }

    // Regular horse mounted -> HorseLimit=2 rejects with RequiresWarhorse.
    assert_eq!(
        session.check_cast(limit2_id, ground_self),
        CastDecision::Rejected(CastRejection::RequiresWarhorse)
    );

    // Swap to Yang Family warhorse (particular 10 -> col17 = 6) -> both HorseLimit=0 and HorseLimit=2 admit.
    equip_item_with_durability(&mut session, 8001, 105, 10, 0xa, 100);
    assert!(matches!(
        session.check_cast(limit0_id, ground_self),
        CastDecision::Admitted(_)
    ));
    assert!(matches!(
        session.check_cast(limit2_id, ground_self),
        CastDecision::Admitted(_)
    ));

    // Swap to special mount (particular 25 -> col17 = 20) -> still warhorse; non-Yang-Family also qualifies.
    equip_item_with_durability(&mut session, 8001, 105, 25, 0xa, 100);
    session.sim.world.get_mut(local_key).unwrap().current_camp = 1;
    assert!(matches!(
        session.check_cast(limit2_id, ground_self),
        CastDecision::Admitted(_)
    ));

    // Dismount -> HorseLimit=2 rejects RequiresWarhorse, HorseLimit=0 admits, Skill 1 (unarmed) admits when weapon removed.
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1e, 0x0000)],
        }),
    );
    assert_eq!(
        session.check_cast(limit2_id, ground_self),
        CastDecision::Rejected(CastRejection::RequiresWarhorse)
    );
    assert!(matches!(
        session.check_cast(limit0_id, ground_self),
        CastDecision::Admitted(_)
    ));
    clear_equip_slot(&mut session, 2);
    assert!(matches!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Admitted(_)
    ));
}

#[test]
fn city_weapon_durability_and_vital_cost_gates_enforce_and_admit_after_fix() {
    let mut session = setup_session_with_items(1);
    session.sim.world.local_skills.apply_learned_level(1, 1);
    session.sim.world.local_skills.apply_learned_level(2, 1);
    feed_session_packet(
        &mut session,
        &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 16, ACTIVE_MPS.1), 0, 2),
    );
    let _ = session.drain_outbound_packets();
    let local_key = session.sim.world.local_player.expect("local player");
    let ground_self = CastTarget::GroundMps {
        x: ACTIVE_MPS.0,
        y: ACTIVE_MPS.1,
    };

    // 1. CastInCity=false (skill 1) rejected in city (entity_flags & 0x8 != 0); CastInCity=true skill admits in city.
    let city_ok_id = (1..=u16::MAX)
        .find_map(|id| {
            let def = session.sim.world.skills.get(id)?;
            let row = session.sim.world.skills.combat_row(id)?;
            if !matches!(def.skill_type % 100, -1..=2)
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
                || row.horse_limit == 2
                || (row.weapon_limit != -1 && (row.weapon_limit & 0x8000) == 0)
                || !row.cast_in_city
            {
                return None;
            }
            let data = session.sim.resolve_skill_level(id, 1)?.ok()?;
            let cast_in_city = data
                .attr_value("skill_cast_in_city")
                .map_or(row.cast_in_city, |v| v != 0);
            let range = data.attr_value("skill_use_range").unwrap_or(row.use_range);
            (cast_in_city
                && range >= 0
                && data.cost_mana() == 0
                && data.attr_value("cost_mana_percent").unwrap_or(0) == 0
                && data.attr_value("cost_life_point").unwrap_or(0) == 0
                && data.attr_value("cost_life_percent").unwrap_or(0) == 0
                && data.attr_value("cost_stamina_point").unwrap_or(0) == 0)
                .then_some(id)
        })
        .expect("real skills.txt must have an active CastInCity=true skill");
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(city_ok_id, 1);

    session.sim.world.get_mut(local_key).unwrap().entity_flags |= 0x8;
    assert_eq!(
        session.request_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::ForbiddenInCity)
    );
    assert!(session.drain_outbound_packets().is_empty());
    assert!(matches!(
        session.check_cast(city_ok_id, ground_self),
        CastDecision::Admitted(_)
    ));
    session.sim.world.get_mut(local_key).unwrap().entity_flags &= !0x8;

    // 2. WeaponLimit=0x8000 (skill 1) vs WeaponLimit=1 (skill 2, gloves) vs broken weapon (durability == 0).
    assert_eq!(
        session.check_cast(2, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::UnarmedForbidden)
    );

    // Equip broken gloves (detail=0, durability=0) -> skill 1 rejects WeaponMismatch, skill 2 rejects WeaponBroken.
    equip_item_with_durability(&mut session, 8100, 0, 1, 2, 0);
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::WeaponMismatch)
    );
    assert_eq!(
        session.check_cast(2, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::WeaponBroken)
    );

    // Repair gloves (durability=40) while mounted -> skill 2 rejects ForbiddenOnHorse.
    equip_item_with_durability(&mut session, 8100, 0, 1, 2, 40);
    equip_item_with_durability(&mut session, 8101, 105, 1, 0xa, 100);
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1e, 0x0008)],
        }),
    );
    assert_eq!(
        session.request_cast(2, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Rejected(CastRejection::ForbiddenOnHorse)
    );
    assert!(session.drain_outbound_packets().is_empty());

    // Dismount with matching intact gloves -> request_cast(2) admits and emits C2S 0x23.
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1e, 0x0000)],
        }),
    );
    assert!(matches!(
        session.request_cast(2, CastTarget::Entity(HOSTILE_NEAR_ID)),
        CastDecision::Admitted(_)
    ));
    assert_eq!(session.drain_outbound_packets().len(), 1);
    session.sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Stand;
    session.sim.loop_rate += 100;

    // 3. Real cost_mana_percent and cost_life_percent gates from real skills.txt.
    // Sync high baseline vitals first.
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x10, 0),
                (0x11, 10_000), // max_life
                (0x12, 0),
                (0x13, 10_000), // life
                (0x14, 0),
                (0x15, 10_000), // max_mana
                (0x16, 0),
                (0x17, 10_000), // mana
                (0x18, 1_000),  // max_stamina
                (0x19, 1_000),  // stamina
            ],
        }),
    );

    let (mana_pct_id, mana_pct_wl, req_mana) = (1..=u16::MAX)
        .find_map(|id| {
            let def = session.sim.world.skills.get(id)?;
            let row = session.sim.world.skills.combat_row(id)?;
            if !matches!(def.skill_type % 100, -1..=2)
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
                || row.horse_limit == 2
            {
                return None;
            }
            let data = session.sim.resolve_skill_level(id, 1)?.ok()?;
            let pct = data.attr_value("cost_mana_percent").unwrap_or(0);
            let range = data.attr_value("skill_use_range").unwrap_or(row.use_range);
            if pct <= 0 || range < 0 {
                return None;
            }
            let total = (data.cost_mana() + (10_000 * pct / 100)).max(1);
            (total <= 10_000).then_some((id, row.weapon_limit, total))
        })
        .expect("real skills.txt must have an active cost_mana_percent skill");
    equip_weapon_for_limit(&mut session, mana_pct_wl, 8200);
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(mana_pct_id, 1);
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x16, 0), (0x17, (req_mana - 1).max(0) as u16)],
        }),
    );
    assert_eq!(
        session.check_cast(mana_pct_id, ground_self),
        CastDecision::Rejected(CastRejection::InsufficientMana {
            required: req_mana,
            available: req_mana - 1,
        })
    );
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x16, 0), (0x17, 10_000)],
        }),
    );
    assert!(matches!(
        session.check_cast(mana_pct_id, ground_self),
        CastDecision::Admitted(_)
    ));

    let (life_pct_id, life_pct_wl, req_life, life_target_type, life_valid_obj) = (1..=u16::MAX)
        .find_map(|id| {
            let def = session.sim.world.skills.get(id)?;
            let row = session.sim.world.skills.combat_row(id)?;
            if !matches!(def.skill_type % 100, -1..=2)
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
                || row.horse_limit == 2
            {
                return None;
            }
            let data = session.sim.resolve_skill_level(id, 1)?.ok()?;
            let pct = data.attr_value("cost_life_percent").unwrap_or(0);
            let range = data.attr_value("skill_use_range").unwrap_or(row.use_range);
            if pct <= 0 || range < 16 {
                return None;
            }
            let mana_req = data.cost_mana()
                + (10_000 * data.attr_value("cost_mana_percent").unwrap_or(0) / 100);
            let total =
                (data.attr_value("cost_life_point").unwrap_or(0) + (10_000 * pct / 100)).max(1);
            let valid_obj = data
                .attr_value("skill_valid_object")
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(row.valid_object);
            (mana_req <= 10_000 && total <= 10_000).then_some((
                id,
                row.weapon_limit,
                total,
                row.target_type,
                valid_obj,
            ))
        })
        .expect("real skills.txt must have an active cost_life_percent skill");
    let life_target = if life_target_type == 0 && (life_valid_obj & 0x2) == 0 {
        CastTarget::Entity(HOSTILE_NEAR_ID)
    } else {
        ground_self
    };
    equip_weapon_for_limit(&mut session, life_pct_wl, 8201);
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(life_pct_id, 1);
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x12, 0), (0x13, (req_life - 1).max(0) as u16)],
        }),
    );
    assert_eq!(
        session.check_cast(life_pct_id, life_target),
        CastDecision::Rejected(CastRejection::InsufficientLife {
            required: req_life,
            available: req_life - 1,
        })
    );
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x12, 0), (0x13, 10_000)],
        }),
    );
    assert!(matches!(
        session.check_cast(life_pct_id, life_target),
        CastDecision::Admitted(_)
    ));
}

#[test]
fn synthetic_skill_table_enforces_cost_life_point_and_cost_stamina_point_in_check_cast() {
    let mut session = setup_session();
    let tsv = concat!(
        "ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tWeaponLimit\tHorseLimit\tCastInCity\tLvlSetScript\tDefaultAttrib1\tDefaultValue1\n",
        "501\tLifePointSkill\t1\t1\t1\t200\t-1\t0\t1\t\tcost_life_point\t150\n",
        "502\tStaminaPointSkill\t1\t1\t1\t200\t-1\t0\t1\t\tcost_stamina_point\t80\n",
    );
    session.sim.world.skills = SkillTable::parse(tsv.as_bytes());
    session.sim.world.local_skills.apply_learned_level(501, 1);
    session.sim.world.local_skills.apply_learned_level(502, 1);

    let ground_self = CastTarget::GroundMps {
        x: ACTIVE_MPS.0,
        y: ACTIVE_MPS.1,
    };

    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x10, 0),
                (0x11, 1_000),
                (0x12, 0),
                (0x13, 149),
                (0x18, 1_000),
                (0x19, 79),
            ],
        }),
    );

    assert_eq!(
        session.check_cast(501, ground_self),
        CastDecision::Rejected(CastRejection::InsufficientLife {
            required: 150,
            available: 149,
        })
    );
    assert_eq!(
        session.check_cast(502, ground_self),
        CastDecision::Rejected(CastRejection::InsufficientStamina {
            required: 80,
            available: 79,
        })
    );

    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x12, 0), (0x13, 150), (0x19, 80)],
        }),
    );

    assert!(matches!(
        session.check_cast(501, ground_self),
        CastDecision::Admitted(_)
    ));
    assert!(matches!(
        session.check_cast(502, ground_self),
        CastDecision::Admitted(_)
    ));
}

#[test]
fn normalizes_target_types_clamps_ground_cast_and_admits_type_10_skill() {
    let mut session = setup_session_with_items(1);
    feed_session_packet(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x10, 0),
                (0x11, 10_000),
                (0x12, 0),
                (0x13, 10_000),
                (0x14, 0),
                (0x15, 10_000),
                (0x16, 0),
                (0x17, 10_000),
                (0x18, 1_000),
                (0x19, 1_000),
            ],
        }),
    );

    let friendly_pos = (ACTIVE_MPS.0 + 120, ACTIVE_MPS.1 + 40);
    feed_session_packet(
        &mut session,
        &npc_sync_packet(FRIENDLY_NPC_ID, friendly_pos, 6, 0),
    );
    let _ = session.drain_outbound_packets();

    // Equip gloves (detail 0) for route 11 skills 105, 107, 108, 112.
    equip_item_with_durability(&mut session, 8300, 0, 1, 2, 100);
    for skill_id in [105, 107, 108, 112] {
        session
            .sim
            .world
            .local_skills
            .apply_learned_level(skill_id, 1);
    }

    // Verify parsed TargetType values from real skills.txt.
    assert_eq!(
        session
            .sim
            .world
            .skills
            .combat_row(105)
            .unwrap()
            .target_type,
        0
    );
    assert_eq!(
        session
            .sim
            .world
            .skills
            .combat_row(107)
            .unwrap()
            .target_type,
        2
    );
    assert_eq!(
        session
            .sim
            .world
            .skills
            .combat_row(112)
            .unwrap()
            .target_type,
        1
    );

    // 1. ID = 107 (UseRange = 96, TargetType = 2): ground click at (+500, 0) clamps to (+96, 0) in C2S 0x23.
    let decision_107 = session.request_cast(
        107,
        CastTarget::GroundMps {
            x: ACTIVE_MPS.0 + 500,
            y: ACTIVE_MPS.1,
        },
    );
    assert_eq!(
        decision_107,
        CastDecision::Admitted(AdmittedCast {
            skill_id: 107,
            skill_level: 1,
            target: CastTarget::GroundMps {
                x: ACTIVE_MPS.0 + 96,
                y: ACTIVE_MPS.1,
            },
            distance_mps: 96,
        })
    );
    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound.len(), 1);
    let attack = match &outbound[0] {
        ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack().expect("attack command"),
        other => panic!("expected NpcCommandSync, got {other:?}"),
    };
    assert_eq!(attack.skill_id, 107);
    assert_eq!(
        attack.target,
        WireAttackTarget::GroundMps {
            x: ACTIVE_MPS.0 + 96,
            y: ACTIVE_MPS.1,
        }
    );

    let local_key = session.sim.world.local_player.expect("local player");
    session.sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Stand;
    session.sim.loop_rate += 100;

    // 2. ID = 105 (TargetType = 0, ValidObject = 2): ground click & friendly entity rewrite to self.
    assert_eq!(
        session.check_cast(
            105,
            CastTarget::GroundMps {
                x: ACTIVE_MPS.0 + 200,
                y: ACTIVE_MPS.1,
            }
        ),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 105,
            skill_level: 1,
            target: CastTarget::Entity(LOCAL_PLAYER_ID),
            distance_mps: 0,
        })
    );
    assert_eq!(
        session.check_cast(105, CastTarget::Entity(FRIENDLY_NPC_ID)),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 105,
            skill_level: 1,
            target: CastTarget::Entity(LOCAL_PLAYER_ID),
            distance_mps: 0,
        })
    );

    // ID = 108 (TargetType = 0, ValidObject = 456): ground click rejects RequiresEntityTarget.
    assert_eq!(
        session.check_cast(
            108,
            CastTarget::GroundMps {
                x: ACTIVE_MPS.0 + 100,
                y: ACTIVE_MPS.1,
            }
        ),
        CastDecision::Rejected(CastRejection::RequiresEntityTarget)
    );

    // 3. ID = 112 (TargetType = 1, UseRange = 640): entity target rewrites to GroundMps at entity's pos.
    assert_eq!(
        session.check_cast(112, CastTarget::Entity(FRIENDLY_NPC_ID)),
        CastDecision::Admitted(AdmittedCast {
            skill_id: 112,
            skill_level: 1,
            target: CastTarget::GroundMps {
                x: friendly_pos.0,
                y: friendly_pos.1,
            },
            distance_mps: jx2_combat::mps_distance(ACTIVE_MPS, friendly_pos),
        })
    );

    // 4. Active Type = 10 skill from real skills.txt is admitted (not Rejected(UnsupportedSkillStyle)).
    let (type10_id, type10_wl) = (1..=u16::MAX)
        .find_map(|id| {
            let def = session.sim.world.skills.get(id)?;
            let row = session.sim.world.skills.combat_row(id)?;
            if def.skill_type % 100 != 10
                || !session.sim.world.skills.is_valid_skill_level(id, 1)
                || row.horse_limit == 2
                || row.use_range < 0
            {
                return None;
            }
            Some((id, row.weapon_limit))
        })
        .expect("real skills.txt must contain an active Type = 10 skill");
    equip_weapon_for_limit(&mut session, type10_wl, 8301);
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(type10_id, 1);
    assert!(
        matches!(
            session.check_cast(
                type10_id,
                CastTarget::GroundMps {
                    x: ACTIVE_MPS.0,
                    y: ACTIVE_MPS.1,
                }
            ),
            CastDecision::Admitted(_)
        ),
        "Type = 10 skill {type10_id} must be admitted"
    );
}
