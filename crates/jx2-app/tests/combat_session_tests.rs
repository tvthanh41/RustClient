//! `TASK-13-19`: End-to-end `GameSession` replay test linking QuickBar/input,
//! cast stage progression, missile lifecycle, overhead feedback, authoritative HP
//! sync, and status survival across local death.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::game_loop::TICK_DURATION;
use jx2_app::{CombatAction, CombatInputOutcome, GameSession, PendingSkillUiCommand};
use jx2_combat::{CastDecision, CastRejection, CastTarget};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_EQUIP};
use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync, S2cNpcDeathSync,
    S2cNpcNormalSync, S2cNpcPosMinSync, S2cNpcTagValueSync,
};
use jx2_protocol::player::{
    AntiAddictionState, S2cNpcNicknameSync, S2cPlayerAttr2Sync, S2cPlayerAttrSync,
    S2cPlayerCharmSync, S2cPlayerNormalSync, S2cPlayerRebornSync,
};
use jx2_protocol::{
    C2sNpcImmedCommandSync, C2sSetQuickBar, ClientPacket, CombatStatusPayload, ItemGridCoord,
    MissileSyncPhase, ProtocolDispatcher, S2cCombatFeedback, S2cCombatStatus, S2cItemSync,
    S2cMissileRemove, S2cMissileSync, S2cOpenUiSync, S2cSyncTaskValue, S2cSyncWorld, ServerPacket,
    WireAttackTarget,
};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{CastReleaseEvent, NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const ENEMY_NPC_ID: u32 = 0x2001;
const SKILL_ID: u16 = 1;
const SKILL_LEVEL: u8 = 1;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-13-19: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-13-19: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-13-19: cannot open {pak_name}: {e}"));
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

fn encode_c2s(packet: &ClientPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_c2s(packet)
        .expect("C2S packet must encode cleanly")
        .to_vec()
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

fn enemy_npc_sync_packet(id: u32, mps: (i32, i32), life_percent: u8) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent,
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
        name: format!("Enemy{id}"),
    }))
}

fn entity_life_percent(session: &GameSession, dw_id: u32) -> u8 {
    let key = session
        .sim
        .world
        .get_by_dw_id(dw_id)
        .expect("entity must exist");
    session
        .sim
        .world
        .get(key)
        .expect("entity slot must exist")
        .life_percent
}

/// Connects the session packet, world tick and render paths for replay. Legacy anchor: 0x004a06b0.
#[test]
fn session_replay_links_cast_projectile_and_authoritative_feedback() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let mut now = Instant::now();

    let enemy_mps = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    );
    let _ = session.drain_outbound_packets();
    feed_s2c(
        &mut session,
        &enemy_npc_sync_packet(ENEMY_NPC_ID, enemy_mps, 100),
    );
    let skill_val = (u32::from(SKILL_ID) | (u32::from(SKILL_LEVEL) << 16)) as i32;
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 3,
            value: skill_val,
        }),
    );

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");

    // 1. QuickBar assign (0x29), shortcut select (zero casts), right-click enemy cast -> 1x 26B 0x23 cmd 3.
    let expected_assign = C2sSetQuickBar::new(0, 0, 4, 0, i32::from(SKILL_ID));
    assert_eq!(
        session.assign_quickbar(0, 0, 4, 0, i32::from(SKILL_ID)),
        Some(expected_assign)
    );
    let assign_outbound = session.drain_outbound_packets();
    assert_eq!(
        assign_outbound,
        vec![ClientPacket::SetQuickBar(expected_assign)]
    );
    let assign_wire = encode_c2s(&assign_outbound[0]);
    assert_eq!(assign_wire.len(), 9);
    assert_eq!(assign_wire[0], 0x29);

    let bind_outcome = session.handle_combat_action(
        CombatAction::DirectShortcutSkill(0),
        &camera,
        None,
        Some(SKILL_ID),
    );
    assert_eq!(
        bind_outcome,
        CombatInputOutcome::BoundShortcut {
            slot: 0,
            skill_id: SKILL_ID,
        }
    );

    let select_outcome =
        session.handle_combat_action(CombatAction::ShortcutSkill(0), &camera, None, None);
    assert_eq!(
        select_outcome,
        CombatInputOutcome::SelectedSkill(SKILL_ID, SKILL_LEVEL)
    );
    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(
        session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Stand
    );
    assert!(session
        .sim
        .world
        .get(local_key)
        .expect("local")
        .active_cast
        .is_none());

    let cast_outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(ENEMY_NPC_ID),
        None,
    );
    assert!(
        matches!(
            cast_outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(_))
        ),
        "expected admitted cast, got {cast_outcome:?}"
    );
    let cast_outbound = session.drain_outbound_packets();
    assert_eq!(cast_outbound.len(), 1);
    match &cast_outbound[0] {
        ClientPacket::NpcCommandSync(cmd) => {
            assert_eq!(cmd.cmd_kind, NpcCommandKind::Attack);
            assert_eq!(u8::from(cmd.cmd_kind), 3);
            assert_eq!(cmd.wire_size(), 26);
        }
        other => panic!("expected ClientPacket::NpcCommandSync, got {other:?}"),
    }
    let cast_wire = encode_c2s(&cast_outbound[0]);
    assert_eq!(cast_wire.len(), 26);
    assert_eq!(cast_wire[0], 0x23);

    // 2. update_simulated spawns Skill 1's missile at cast start, advances Attack -> Cast (1 CastReleaseEvent, 0-cd ready) -> Stand.
    let active_cast = session
        .sim
        .world
        .get(local_key)
        .expect("local")
        .active_cast
        .expect("active_cast must be attached");
    let release_frame = active_cast.release_frame;
    let total_frames = active_cast.total_frames;
    assert!(release_frame > 1);

    let mut saw_world_missile = !session.sim.world.missiles.is_empty();
    let mut saw_rendered_missile = false;
    for _ in 0..(release_frame - 1) {
        now += TICK_DURATION;
        let frame = session.update_simulated(TICK_DURATION, now, &camera);
        saw_world_missile |= !session.sim.world.missiles.is_empty();
        saw_rendered_missile |= !frame.missiles.is_empty();
        let local = session.sim.world.get(local_key).expect("local");
        assert_eq!(local.doing, NpcDoing::Attack);
        assert!(session.sim.world.drain_cast_release_events().is_empty());
    }
    assert!(
        saw_world_missile,
        "expected Skill {SKILL_ID} missile spawned in WorldState from cast start"
    );

    now += TICK_DURATION;
    let release_frame_render = session.update_simulated(TICK_DURATION, now, &camera);
    saw_rendered_missile |= !release_frame_render.missiles.is_empty();
    let releases = session.sim.world.drain_cast_release_events();
    assert_eq!(
        releases,
        vec![CastReleaseEvent {
            caster_dw_id: LOCAL_PLAYER_ID,
            skill_id: SKILL_ID,
            skill_level: SKILL_LEVEL,
            target: WireAttackTarget::EntityId(ENEMY_NPC_ID),
            tick: session.sim.loop_rate,
        }]
    );
    let local = session.sim.world.get(local_key).expect("local");
    if total_frames > release_frame {
        assert_eq!(local.doing, NpcDoing::Cast);
        assert!(local.active_cast.expect("still casting").released);
    } else {
        assert_eq!(local.doing, NpcDoing::Stand);
        assert!(local.active_cast.is_none());
    }
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            SKILL_ID,
            session.sim.loop_rate,
            &session.sim.world.skill_mutex,
        ),
        0,
        "0-cooldown normal attack (ID=1) must stay ready after release"
    );
    assert_eq!(session.quickbar_page_views(0)[0].cooldown_fraction, 0.0);

    for _ in release_frame..total_frames {
        now += TICK_DURATION;
        let frame = session.update_simulated(TICK_DURATION, now, &camera);
        saw_rendered_missile |= !frame.missiles.is_empty();
    }
    for _ in 0..16 {
        if saw_rendered_missile {
            break;
        }
        now += TICK_DURATION;
        let frame = session.update_simulated(TICK_DURATION, now, &camera);
        saw_rendered_missile |= !frame.missiles.is_empty();
    }
    assert!(
        saw_rendered_missile,
        "expected spawned missile to enter RenderFrame after wait ticks"
    );
    let local = session.sim.world.get(local_key).expect("local");
    assert_eq!(local.doing, NpcDoing::Stand);
    assert_eq!(local.active_cast, None);

    // Second cast interrupted by S2C 0x26 Hurt before release_frame suppresses release.
    let remaining_cd = session.sim.world.cooldowns.remaining_ticks(
        SKILL_ID,
        session.sim.loop_rate,
        &session.sim.world.skill_mutex,
    );
    for _ in 0..remaining_cd {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    let second_cast = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(ENEMY_NPC_ID),
        None,
    );
    assert!(matches!(
        second_cast,
        CombatInputOutcome::Cast(CastDecision::Admitted(_))
    ));
    assert_eq!(session.drain_outbound_packets().len(), 1);
    assert_eq!(
        session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Attack
    );

    now += TICK_DURATION;
    let _ = session.update_simulated(TICK_DURATION, now, &camera);
    assert!(session.sim.world.drain_cast_release_events().is_empty());

    let hurt_frames = 4i32;
    feed_s2c(
        &mut session,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: LOCAL_PLAYER_ID,
            cmd_kind: NpcCommandKind::Hurt,
            param_x: 0,
            param_y: hurt_frames,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
    );
    let local = session.sim.world.get(local_key).expect("local");
    assert_eq!(local.doing, NpcDoing::Hurt);
    assert_eq!(local.active_cast, None);

    for _ in 0..(hurt_frames as u32 + total_frames) {
        now += TICK_DURATION;
        let _ = session.update_simulated(TICK_DURATION, now, &camera);
    }
    let local = session.sim.world.get(local_key).expect("local");
    assert_eq!(local.doing, NpcDoing::Stand);
    assert_eq!(local.active_cast, None);
    assert!(session.sim.world.drain_cast_release_events().is_empty());

    // 3. Server 0x2b / 0x75 advances and removes projectile; 0x35 adds feedback without changing life_percent;
    //    independent 0x24 / 0x25 HP sync updates life_percent; 0x4d status 0x96 (37 ticks) survives local 0x2a death.
    let moving_skill_id = (1..=512u16)
        .find(|&id| {
            session
                .sim
                .world
                .skills
                .combat_row(id)
                .and_then(|row| {
                    session
                        .sim
                        .world
                        .missile_table
                        .get_def(row.missile_id)
                        .map(|def| (row.missile_id, def))
                })
                .is_some_and(|(mid, def)| {
                    mid != 0 && def.missile_type != 1 && def.speed > 0 && def.move_kind != 0
                })
        })
        .expect("real VFS must contain at least one moving missile skill");
    let missiles_before_sync = session.sim.world.missiles.len();
    feed_s2c(
        &mut session,
        &ServerPacket::MissileSync(S2cMissileSync {
            phase: MissileSyncPhase::Fly,
            skill_level: SKILL_LEVEL,
            skill_id: moving_skill_id,
            mps_x: ACTIVE_MPS.0 + 128,
            mps_y: ACTIVE_MPS.1 + 128,
            missile_id: 9001,
            launcher_dw_id: LOCAL_PLAYER_ID,
        }),
    );
    now += TICK_DURATION;
    let missile_frame_1 = session.update_simulated(TICK_DURATION, now, &camera);
    assert_eq!(
        session.sim.world.missiles.len(),
        missiles_before_sync + 1,
        "server missile 9001 must be active"
    );
    let m1_pos = missile_frame_1
        .missiles
        .last()
        .expect("missile render descriptor must exist")
        .world_mps;

    now += TICK_DURATION;
    let missile_frame_2 = session.update_simulated(TICK_DURATION, now, &camera);
    let m2_pos = missile_frame_2
        .missiles
        .last()
        .expect("missile render descriptor must remain active")
        .world_mps;
    assert_ne!(m2_pos, m1_pos, "missile 9001 must advance across ticks");

    feed_s2c(
        &mut session,
        &ServerPacket::MissileRemove(S2cMissileRemove { missile_id: 9001 }),
    );
    now += TICK_DURATION;
    let after_remove = session.update_simulated(TICK_DURATION, now, &camera);
    assert_eq!(
        session.sim.world.missiles.len(),
        missiles_before_sync,
        "0x75 MissileRemove must remove missile 9001"
    );
    assert!(
        after_remove.missiles.len() < missile_frame_2.missiles.len(),
        "0x75 MissileRemove must drop missile 9001 from RenderFrame"
    );

    // 0x35 adds overhead feedback without changing life_percent.
    assert_eq!(entity_life_percent(&session, LOCAL_PLAYER_ID), 100);
    assert_eq!(entity_life_percent(&session, ENEMY_NPC_ID), 100);
    feed_s2c(
        &mut session,
        &ServerPacket::CombatFeedback(S2cCombatFeedback {
            opcode: S2cCombatFeedback::HIT_OPCODE,
            target_dw_id: ENEMY_NPC_ID,
            amount: 250,
            raw_kind: 0,
        }),
    );
    let feedback_frame = session.update_simulated(Duration::ZERO, now, &camera);
    assert!(
        feedback_frame
            .combat_feedback
            .iter()
            .any(|fb| fb.entity_dw_id == ENEMY_NPC_ID && fb.amount == 250),
        "0x35 must add overhead combat feedback descriptor"
    );
    assert_eq!(entity_life_percent(&session, LOCAL_PLAYER_ID), 100);
    assert_eq!(entity_life_percent(&session, ENEMY_NPC_ID), 100);

    // Independent 0x25 HP sync updates enemy life_percent and RenderFrame health bar.
    feed_s2c(
        &mut session,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: ENEMY_NPC_ID,
            position: PackedNpcPosition {
                mps_x: enemy_mps.0 as u32,
                mps_y: enemy_mps.1 as u32,
                life_percent: 40,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 1 << 4,
            flags2: 0,
        }),
    );
    assert_eq!(entity_life_percent(&session, ENEMY_NPC_ID), 40);
    let hp_sync_frame = session.update_simulated(Duration::ZERO, now, &camera);
    let enemy_overlay = hp_sync_frame
        .overlays
        .iter()
        .find(|ov| ov.entity_id == ENEMY_NPC_ID)
        .expect("enemy overlay must exist");
    assert_eq!(
        enemy_overlay.health_bar.as_ref().map(|hb| hb.life_percent),
        Some(40)
    );

    // 0x4d status 0x96 (37 ticks) survives local 0x2a death with deadline now + 36.
    let status_now = session.sim.loop_rate as i64;
    feed_s2c(
        &mut session,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 0x96,
            active: true,
            duration_ticks: 37,
            payload: CombatStatusPayload::None,
        }),
    );
    assert!(session.sim.world.local_statuses.is_active(0x96));
    assert_eq!(
        session.sim.world.local_statuses.deadline(0x96),
        Some(status_now + 37)
    );

    feed_s2c(
        &mut session,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: LOCAL_PLAYER_ID,
            param: 0,
        }),
    );
    assert_eq!(
        session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Death
    );
    assert!(session.sim.world.local_statuses.is_active(0x96));
    assert_eq!(
        session.sim.world.local_statuses.deadline(0x96),
        Some(status_now + 36)
    );
    let death_frame = session.update_simulated(Duration::ZERO, now, &camera);
    assert!(
        death_frame
            .local_statuses
            .iter()
            .any(|st| st.status_id == 0x96),
        "0x96 status must remain visible in RenderFrame after local 0x2a death"
    );
}

#[test]
fn skill_sync_auto_selects_default_active_skill() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    );
    assert!(session.left_skill.is_none());
    assert!(session.right_skill.is_none());

    // Non-active (passive) skills must not be auto-selected for right_skill.
    let passive_id = (1..=u16::MAX)
        .find(|&id| {
            session.sim.world.skills.get(id).is_some()
                && !session.sim.world.skills.is_right_selectable(id)
                && !matches!(
                    session.sim.world.skills.get(id).map(|d| d.skill_type % 100),
                    Some(-1)
                )
                && session.sim.world.skills.is_valid_skill_level(id, 1)
        })
        .expect("real VFS must contain at least one non-active skill");
    let passive_val = (u32::from(passive_id) | (1u32 << 16)) as i32;
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 3,
            value: passive_val,
        }),
    );
    assert_eq!(session.left_skill, Some((1, 1)));
    assert!(session.right_skill.is_none());

    let right_skill_id = (1..=u16::MAX)
        .find(|&id| {
            session.sim.world.skills.is_right_selectable(id)
                && session.sim.world.skills.is_valid_skill_level(id, 1)
        })
        .expect("real VFS must contain at least one right-selectable skill");
    let skill_val = (u32::from(right_skill_id) | (1u32 << 16)) as i32;
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 3,
            value: skill_val,
        }),
    );
    assert_eq!(session.left_skill, Some((1, 1)));
    assert_eq!(session.right_skill, Some((right_skill_id, 1)));
}

#[test]
fn skill_sync_keeps_existing_selection() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    );
    assert!(session.left_skill.is_none());
    assert!(session.right_skill.is_none());

    let first_right = (1..=u16::MAX)
        .find(|&id| {
            session.sim.world.skills.is_right_selectable(id)
                && session.sim.world.skills.is_valid_skill_level(id, 1)
        })
        .expect("real VFS must contain a right-selectable skill");
    let other_right = (first_right + 1..=u16::MAX)
        .find(|&id| {
            session.sim.world.skills.is_right_selectable(id)
                && session.sim.world.skills.is_valid_skill_level(id, 1)
        })
        .expect("real VFS must contain another right-selectable skill");

    session
        .sim
        .world
        .local_skills
        .apply_learned_level(other_right, 1);
    assert!(session.select_right_skill(other_right, None));
    assert_eq!(session.right_skill, Some((other_right, 1)));

    let skill_val = (u32::from(first_right) | (1u32 << 16)) as i32;
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 3,
            value: skill_val,
        }),
    );
    assert_eq!(session.right_skill, Some((other_right, 1)));
}

#[test]
fn left_and_right_skill_candidates_and_weapon_swap_sync() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    );

    // Learn cbtest-like skills: 107 (CastInLeftKey=1), 105 (CastInLeftKey=0), 103 (Passive).
    session.sim.world.local_skills.apply_learned_level(107, 1);
    session.sim.world.local_skills.apply_learned_level(105, 1);
    session.sim.world.local_skills.apply_learned_level(103, 1);

    assert_eq!(session.default_normal_attack_skill(), 1);
    assert_eq!(session.left_skill_candidates(), vec![(1, 1), (107, 1)]);
    assert_eq!(session.right_skill_candidates(), vec![(105, 1), (107, 1)]);

    // Initialize default left_skill = (1, 1) via PlayerAttrSync, then equip gloves (detail 0 -> ID 2).
    let attr_val = (105u32 | (1u32 << 16)) as i32;
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 3,
            value: attr_val,
        }),
    );
    assert_eq!(session.left_skill, Some((1, 1)));

    let catalog = session.item_catalog().expect("item_catalog configured");
    let gloves = (1..=100u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 0,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("real VFS catalog must contain gloves (detail 0)");
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9101,
            gloves.genre,
            gloves.detail,
            gloves.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        ))),
    );
    assert_eq!(session.default_normal_attack_skill(), 2);
    assert_eq!(session.left_skill, Some((2, 1)));
    assert_eq!(session.left_skill_candidates(), vec![(2, 1), (107, 1)]);

    // Unequipping gloves reverts default normal attack and left_skill back to ID 1.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(jx2_protocol::S2cItemRemove { item_id: 9101 }),
    );
    assert_eq!(session.default_normal_attack_skill(), 1);
    assert_eq!(session.left_skill, Some((1, 1)));

    // Re-equip gloves (WeaponLimit=1 for 107/105) and verify:
    // 1) MouseAction admits unlearned weapon-swapped default normal attack ID 2 (while unlearned ID 1 rejects),
    // 2) MouseAction -> left_skill (107) and MouseForce1 -> right_skill (105).
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9102,
            gloves.genre,
            gloves.detail,
            gloves.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        ))),
    );
    assert_eq!(session.left_skill, Some((2, 1)));
    assert!(session.sim.world.local_skills.base_level(2).is_none());
    assert!(session.sim.world.local_skills.base_level(1).is_none());

    let camera = IsometricCamera::new(1280, 720);
    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    feed_s2c(
        &mut session,
        &enemy_npc_sync_packet(ENEMY_NPC_ID, near_pos, 100),
    );
    assert_eq!(
        session.check_cast(1, CastTarget::Entity(ENEMY_NPC_ID)),
        CastDecision::Rejected(CastRejection::SkillNotLearned),
        "unlearned non-active default normal attack (ID 1 while gloves equipped) must still reject"
    );
    let default_left_outcome = session.handle_combat_action(
        CombatAction::MouseAction {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(ENEMY_NPC_ID),
        None,
    );
    match default_left_outcome {
        CombatInputOutcome::Cast(CastDecision::Admitted(admitted)) => {
            assert_eq!(admitted.skill_id, 2);
            assert_eq!(admitted.skill_level, 1);
        }
        other => panic!("expected left-click cast of unlearned weapon-swapped ID 2, got {other:?}"),
    }
    session.sim.step_ticks(40);

    assert!(session.select_left_skill(107, Some(1)));
    assert!(session.select_right_skill(105, Some(1)));
    let left_outcome = session.handle_combat_action(
        CombatAction::MouseAction {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(ENEMY_NPC_ID),
        None,
    );
    match left_outcome {
        CombatInputOutcome::Cast(CastDecision::Admitted(admitted)) => {
            assert_eq!(admitted.skill_id, 107);
        }
        other => panic!("expected left-click cast of 107, got {other:?}"),
    }
    session.sim.step_ticks(40);
    let right_outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(ENEMY_NPC_ID),
        None,
    );
    match right_outcome {
        CombatInputOutcome::Cast(CastDecision::Admitted(admitted)) => {
            assert_eq!(admitted.skill_id, 105);
        }
        other => panic!("expected right-click cast of 105, got {other:?}"),
    }
}

#[test]
fn toggle_mount_requires_horse_slot_and_tracks_s2c_0x34_riding_state() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(0xa)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    );
    let _ = session.drain_outbound_packets();

    // Without a horse in slot 0xa, toggle_mount returns None and emits nothing.
    assert_eq!(session.toggle_mount(), None);
    assert!(session.drain_outbound_packets().is_empty());

    // Equip a horse in slot 0xa (ROOM_EQUIP, 0, 10).
    let catalog = session.item_catalog().expect("item_catalog configured");
    let horse = (1..=100u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 105,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("real VFS catalog must contain a horse item (detail 105)");
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9001,
            horse.genre,
            horse.detail,
            horse.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 0xa),
        ))),
    );

    // Mounted via S2C 0x34 tag 0x03 -> toggle_mount emits C2S 0x24 cmd=6 (Dismount).
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x03, 15)],
        }),
    );
    assert_eq!(session.toggle_mount(), Some(false));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: LOCAL_PLAYER_ID,
            cmd_kind: NpcCommandKind::from(6),
            param_x: 0,
            param_y: 0,
            param_z: 0,
        })]
    );

    // S2C 0x34 tag 0x1e clears bit 0x0008 -> toggle_mount emits C2S 0x24 cmd=5 (Mount).
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1e, 0x0001)],
        }),
    );
    assert_eq!(session.toggle_mount(), Some(true));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: LOCAL_PLAYER_ID,
            cmd_kind: NpcCommandKind::from(5),
            param_x: 0,
            param_y: 0,
            param_z: 0,
        })]
    );

    // S2C 0x34 tag 0x1e sets bit 0x0008 -> toggle_mount emits C2S 0x24 cmd=6 (Dismount).
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1e, 0x0009)],
        }),
    );
    assert_eq!(session.toggle_mount(), Some(false));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: LOCAL_PLAYER_ID,
            cmd_kind: NpcCommandKind::from(6),
            param_x: 0,
            param_y: 0,
            param_z: 0,
        })]
    );

    // Blocking doing state (Death / Corpse / Special4 / SpecialSkill) returns None.
    let key = session.sim.world.local_player.expect("local player");
    session.sim.world.get_mut(key).unwrap().doing = NpcDoing::Special4;
    assert_eq!(session.toggle_mount(), None);
    assert!(session.drain_outbound_packets().is_empty());

    session.sim.world.get_mut(key).unwrap().doing = NpcDoing::SpecialSkill;
    assert_eq!(session.toggle_mount(), None);
    assert!(session.drain_outbound_packets().is_empty());

    // Local sit_requested also blocks mounting/dismounting until standing back up.
    session.sim.world.get_mut(key).unwrap().doing = NpcDoing::Stand;
    assert!(session.toggle_sit());
    let _ = session.drain_outbound_packets();
    assert_eq!(session.toggle_mount(), None);
    assert!(session.drain_outbound_packets().is_empty());

    assert!(!session.toggle_sit());
    let _ = session.drain_outbound_packets();
    assert_eq!(session.toggle_mount(), Some(false));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: LOCAL_PLAYER_ID,
            cmd_kind: NpcCommandKind::from(6),
            param_x: 0,
            param_y: 0,
            param_z: 0,
        })]
    );
}

#[test]
fn toggle_mount_channel_timer_progresses_and_cancels_on_interrupts() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(0xa)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    );
    let catalog = session.item_catalog().expect("item_catalog configured");
    let horse = (1..=100u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 105,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("horse item");
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9001,
            horse.genre,
            horse.detail,
            horse.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 0xa),
        ))),
    );
    let _ = session.drain_outbound_packets();

    // 1. Field mount starts a 90-tick channel ("Thú cưỡi(0%)" -> completes at 90 ticks).
    assert_eq!(session.gather_progress(), None);
    assert_eq!(session.toggle_mount(), Some(true));
    assert_eq!(
        session.gather_progress(),
        Some((0.0, "Thú cưỡi(0%)".to_string()))
    );
    session.step_ticks(45);
    assert_eq!(
        session.gather_progress(),
        Some((0.5, "Thú cưỡi(50%)".to_string()))
    );
    // Re-invoking toggle_mount mid-channel for the same target riding state is ignored.
    let _ = session.drain_outbound_packets();
    assert_eq!(session.toggle_mount(), None);
    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(
        session.gather_progress(),
        Some((0.5, "Thú cưỡi(50%)".to_string()))
    );
    session.step_ticks(44);
    let (pct, label) = session.gather_progress().expect("still active at tick 89");
    assert!((pct - (89.0 / 90.0)).abs() < 1e-5);
    assert_eq!(label, "Thú cưỡi(98%)");
    session.step_ticks(1);
    assert_eq!(session.gather_progress(), None);

    // 2. City/peace flag (entity_flags & 0x8) uses a 1-tick channel.
    let key = session.sim.world.local_player.expect("local player");
    session.sim.world.get_mut(key).unwrap().entity_flags |= 0x8;
    assert_eq!(session.toggle_mount(), Some(true));
    assert_eq!(
        session.gather_progress(),
        Some((0.0, "Thú cưỡi(0%)".to_string()))
    );
    session.step_ticks(1);
    assert_eq!(session.gather_progress(), None);
    session.sim.world.get_mut(key).unwrap().entity_flags &= !0x8;

    // 3. S2C 0x34 tag 0x1e flipping riding state clears active channel.
    assert_eq!(session.toggle_mount(), Some(true));
    assert!(session.gather_progress().is_some());
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1e, 0x0009)],
        }),
    );
    assert_eq!(session.gather_progress(), None);

    // 4. Dismount uses a 1-tick channel.
    assert_eq!(session.toggle_mount(), Some(false));
    assert!(session.gather_progress().is_some());
    session.step_ticks(1);
    assert_eq!(session.gather_progress(), None);

    // 5. Movement clears active mount channel.
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1e, 0x0001)],
        }),
    );
    assert_eq!(session.toggle_mount(), Some(true));
    assert!(session.gather_progress().is_some());
    let camera = jx2_render::IsometricCamera::new(800, 600);
    let screen = camera.world_to_screen(jx2_render::WorldMpsCoord::new_2d(
        ACTIVE_MPS.0 + 64,
        ACTIVE_MPS.1,
    ));
    assert!(session.request_click_move(&camera, screen));
    assert_eq!(session.gather_progress(), None);
}

#[test]
fn toggle_mount_channel_cancelled_by_sit_attack_and_death() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(0xa)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    feed_s2c(&mut session, &sync_world_packet(100, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    );
    let catalog = session.item_catalog().expect("item_catalog configured");
    let horse = (1..=100u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 105,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("horse item");
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9001,
            horse.genre,
            horse.detail,
            horse.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 0xa),
        ))),
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(SKILL_ID, u16::from(SKILL_LEVEL));
    let _ = session.drain_outbound_packets();

    // 1. Sit interrupts active mount channel; stand keeps it cleared.
    assert_eq!(session.toggle_mount(), Some(true));
    assert!(session.gather_progress().is_some());
    assert!(session.toggle_sit());
    assert_eq!(session.gather_progress(), None);
    assert!(!session.toggle_sit());
    assert_eq!(session.gather_progress(), None);

    // 2. Admitted attack (request_cast) interrupts active mount channel.
    assert_eq!(session.toggle_mount(), Some(true));
    assert!(session.gather_progress().is_some());
    let decision = session.request_cast(
        SKILL_ID,
        CastTarget::GroundMps {
            x: ACTIVE_MPS.0 + 32,
            y: ACTIVE_MPS.1,
        },
    );
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected admitted cast, got {decision:?}"
    );
    assert_eq!(session.gather_progress(), None);

    // Return to Stand after cast finishes.
    session.step_ticks(30);
    let key = session.sim.world.local_player.expect("local player");
    assert_eq!(session.sim.world.get(key).unwrap().doing, NpcDoing::Stand);

    // 3. Death via NpcDeathSync interrupts active mount channel.
    assert_eq!(session.toggle_mount(), Some(true));
    assert!(session.gather_progress().is_some());
    feed_s2c(
        &mut session,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: LOCAL_PLAYER_ID,
            param: 0,
        }),
    );
    assert_eq!(session.sim.world.get(key).unwrap().doing, NpcDoing::Death);
    assert_eq!(session.gather_progress(), None);

    // 4. Death via NpcNormalSync (0x24 state_byte = 5 -> Death) interrupts active mount channel.
    let mut local_normal = match enemy_npc_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS, 100) {
        ServerPacket::NpcNormalSync(p) => p,
        _ => unreachable!(),
    };
    local_normal.state_byte = 1; // INITIAL_DOING_TABLE[1] = 2 -> NpcDoing::Stand
    feed_s2c(
        &mut session,
        &ServerPacket::NpcNormalSync(local_normal.clone()),
    );
    assert_eq!(session.sim.world.get(key).unwrap().doing, NpcDoing::Stand);
    assert_eq!(session.toggle_mount(), Some(true));
    assert!(session.gather_progress().is_some());
    local_normal.state_byte = 5; // INITIAL_DOING_TABLE[5] = 8 -> NpcDoing::Death
    feed_s2c(&mut session, &ServerPacket::NpcNormalSync(local_normal));
    assert_eq!(session.sim.world.get(key).unwrap().doing, NpcDoing::Death);
    assert_eq!(session.gather_progress(), None);
}

#[test]
fn open_ui_sync_skill_queues_pending_command_for_params_0_1_2() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    assert_eq!(session.take_pending_skill_ui_sync(), None);

    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 2)),
    );
    assert_eq!(
        session.take_pending_skill_ui_sync(),
        Some(PendingSkillUiCommand::Open { learn_mode: true })
    );
    assert_eq!(session.take_pending_skill_ui_sync(), None);

    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 1)),
    );
    assert_eq!(
        session.take_pending_skill_ui_sync(),
        Some(PendingSkillUiCommand::Open { learn_mode: false })
    );

    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 0)),
    );
    assert_eq!(
        session.take_pending_skill_ui_sync(),
        Some(PendingSkillUiCommand::Close)
    );

    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 99)),
    );
    assert_eq!(session.take_pending_skill_ui_sync(), None);

    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
    );
    assert_eq!(session.take_pending_skill_ui_sync(), None);
}

#[test]
fn game_session_syncs_reborn_0_to_10_reputation_charm_titles_and_uplevel_exp() {
    let sim = WorldSimulation::new(real_vfs()).expect("world init");
    let mut session = GameSession::new(sim);
    let formula = session.sim.world.combat_formula;

    feed_s2c(&mut session, &sync_world_packet(3, ACTIVE_CENTER));
    feed_s2c(
        &mut session,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
    );
    assert_eq!(session.local_reborn(), 0);
    assert_eq!(
        session.local_next_level_exp(),
        session.sim.world.level_exp.next_level_exp(30, 0)
    );

    // 1. Reborn 3 via S2C 0x50 task 0x602 -> uplevel.txt & Dodge/Accuracy & BaseInfo
    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x602,
            value: 0x0203,
        }),
    );
    assert_eq!(session.local_reborn(), 3);
    assert_eq!(session.local_cultural(), 2);
    assert_eq!(session.local_player_base_info().unwrap().reborn, 3);
    assert_eq!(
        session.local_next_level_exp(),
        session.sim.world.level_exp.next_level_exp(30, 0)
    );
    assert!(session.local_next_level_exp().is_some());
    let attrs3 = session.local_combat_attributes().unwrap();
    assert_eq!(attrs3.dodge, formula.dodge(3, 30, [0; 5], 0));
    assert_eq!(attrs3.accuracy, formula.accuracy(3, 30, [0; 5], 0));

    // 2. Reborn 10 (reborn_hi = 5) via S2C 0x87 -> overrides task 0x602
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerRebornSync(Box::new(S2cPlayerRebornSync::new(5, 4))),
    );
    assert_eq!(session.local_reborn(), 10);
    assert_eq!(session.local_cultural(), 4);
    assert_eq!(session.local_player_base_info().unwrap().reborn, 10);
    assert_eq!(
        session.local_next_level_exp(),
        session.sim.world.level_exp.next_level_exp(30, 5)
    );
    assert!(session.local_next_level_exp().is_some());
    let attrs10 = session.local_combat_attributes().unwrap();
    assert_eq!(attrs10.dodge, formula.dodge(10, 30, [0; 5], 0));
    assert_eq!(attrs10.accuracy, formula.accuracy(10, 30, [0; 5], 0));

    assert!(
        !session.sim.world.title_table.is_empty(),
        "real PAK \\settings\\player\\title.txt must load non-empty"
    );
    let ((real_genre, real_detail), real_title) = session
        .sim
        .world
        .title_table
        .iter()
        .next()
        .expect("real title.txt must have at least one entry");
    let real_title = real_title.to_string();
    assert!(!real_title.is_empty());
    assert_eq!(
        session.resolve_title(real_genre, real_detail),
        Some(real_title.as_str())
    );

    // 3. Reputation (0x34 tags 0x1c/0x1d), Charm (0xa4), Nickname (0x5e), Titles (0x32/0x33)
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1c, 0x0100), (0x1d, 0x0002)],
        }),
    );
    assert_eq!(session.local_reputation(), 0x0002_0100);
    assert_eq!(
        session.local_player_base_info().unwrap().reputation,
        0x0002_0100
    );

    feed_s2c(
        &mut session,
        &ServerPacket::PlayerCharmSync(S2cPlayerCharmSync::new(987)),
    );
    assert_eq!(session.local_charm(), 987);

    feed_s2c(
        &mut session,
        &ServerPacket::NpcNicknameSync(S2cNpcNicknameSync::new(LOCAL_PLAYER_ID, "Hiệp Khách")),
    );
    assert_eq!(session.local_nickname(), Some("Hiệp Khách"));

    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync::add_title(1, 5)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttr2Sync(S2cPlayerAttr2Sync::active_title(LOCAL_PLAYER_ID, 1, 5)),
    );
    assert_eq!(session.local_owned_titles(), &[(1, 5)]);
    assert_eq!(session.local_active_title(), Some((1, 5)));

    // 4. Outbound title selection (C2S 0x26/0x0d) & nickname commit (C2S 0x46)
    let _ = session.drain_outbound_packets();
    session.queue_select_title(1, 5);
    assert!(session.queue_set_nickname("Tân Biệt Hiệu"));
    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound.len(), 2);
    assert_eq!(
        encode_c2s(&outbound[0]),
        vec![0x26, 0x0d, 0x01, 0x00, 0x05, 0x00]
    );
    assert_eq!(encode_c2s(&outbound[1])[0], 0x46);
}
