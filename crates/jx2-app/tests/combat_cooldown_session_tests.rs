//! `TASK-13-21-01`: Session-level seam tests proving `S2C 0x70` (`AttributeSetSync`)
//! forwarding, subtracted `timing_adjust`, and equipment cooldown modifiers flow through
//! `GameSession::request_cast` and `GameSession::trigger_quickbar_slot`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::{CombatAction, CombatInputOutcome, GameSession};
use jx2_combat::{CastDecision, CastTarget, SkillCombatRow, SkillDef};
use jx2_protocol::combat::S2cSkillModifierRecord;
use jx2_protocol::player::{AntiAddictionState, S2cAttributeSetSync, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 0x1001;
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-13-21-01: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-13-21-01: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-13-21-01: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(session.feed_network_frame(&bytes));
}

fn make_session() -> GameSession {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: ACTIVE_CENTER.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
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
            map_x: ACTIVE_MPS.0,
            map_y: ACTIVE_MPS.1,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "CooldownSessionHero".to_string(),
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
        })),
    );
    session
}

fn feed_modifier(session: &mut GameSession, skill_id: u16, timing_adjust: i16) {
    feed_s2c(
        session,
        &ServerPacket::SkillModifierSync(S2cSkillModifierRecord {
            skill_id: skill_id as i16,
            field_0: 0,
            timing_adjust,
            field_4: 0,
            field_6: 0,
            field_2: 0,
            completion_byte: 0,
            field_c: 0,
        }),
    );
}

fn feed_attr(session: &mut GameSession, attr_id: u32, value: i32) {
    feed_s2c(
        session,
        &ServerPacket::AttributeSetSync(S2cAttributeSetSync::new(LOCAL_PLAYER_ID, attr_id, value)),
    );
}

fn install_synthetic_cast_skill(session: &mut GameSession, skill_id: u16, cast_interval: i32) {
    session.sim.world.skills.insert(SkillDef {
        id: skill_id,
        skill_type: 17,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    session.sim.world.skills.insert_combat_row(
        skill_id,
        SkillCombatRow {
            default_attribs: vec![("skill_cast_interval".to_string(), cast_interval)],
            target_type: 1,
            use_range: 500,
            ..SkillCombatRow::default()
        },
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(skill_id, 2);
}

#[test]
fn request_cast_applies_subtracted_timing_adjust_and_equipment_cooldown_attrs() {
    const SKILL_ID: u16 = 9510;
    let mut session = make_session();
    install_synthetic_cast_skill(&mut session, SKILL_ID, 30);

    // timing_adjust = 5, 0x3c = -10%, 0x96 = 2, 0x14d = (SKILL_ID << 16) | 3.
    // 30 * 90 / 100 = 27; flat = -5 - 2 - 3 = -10 -> 17 (skill_type 17 has action_offset = 0).
    feed_modifier(&mut session, SKILL_ID, 5);
    feed_attr(&mut session, 0x3c, -10);
    feed_attr(&mut session, 0x96, 2);
    feed_attr(
        &mut session,
        0x14d,
        (((u32::from(SKILL_ID)) << 16) | 3) as i32,
    );

    let decision = session.request_cast(
        SKILL_ID,
        CastTarget::GroundMps {
            x: ACTIVE_MPS.0 + 32,
            y: ACTIVE_MPS.1,
        },
    );
    assert!(
        matches!(decision, CastDecision::Admitted(_)),
        "expected cast admitted, got {decision:?}"
    );
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            SKILL_ID,
            session.sim.loop_rate,
            &session.sim.world.skill_mutex,
        ),
        17
    );

    // Fresh session with 0x16f = 100 forces instant reset (remaining_ticks == 0).
    let mut reset_session = make_session();
    install_synthetic_cast_skill(&mut reset_session, SKILL_ID, 30);
    feed_attr(&mut reset_session, 0x16f, 100);
    let reset_decision = reset_session.request_cast(
        SKILL_ID,
        CastTarget::GroundMps {
            x: ACTIVE_MPS.0 + 32,
            y: ACTIVE_MPS.1,
        },
    );
    assert!(
        matches!(reset_decision, CastDecision::Admitted(_)),
        "expected reset cast admitted, got {reset_decision:?}"
    );
    assert_eq!(
        reset_session.sim.world.cooldowns.remaining_ticks(
            SKILL_ID,
            reset_session.sim.loop_rate,
            &reset_session.sim.world.skill_mutex,
        ),
        0
    );
}

#[test]
fn quickbar_type25_skill_applies_subtracted_timing_adjust_and_equipment_cooldown_attrs() {
    const TYPE25_ID: u16 = 9511;
    let mut session = make_session();
    session.sim.world.skills.insert(SkillDef {
        id: TYPE25_ID,
        skill_type: 25,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    session.sim.world.skills.insert_combat_row(
        TYPE25_ID,
        SkillCombatRow {
            default_attribs: vec![("skill_cast_interval".to_string(), 18)],
            ..SkillCombatRow::default()
        },
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(TYPE25_ID, 2);
    feed_modifier(&mut session, TYPE25_ID, 4);
    feed_attr(&mut session, 0x96, 2);
    assert!(session
        .assign_quickbar(0, 4, 4, 2, i32::from(TYPE25_ID))
        .is_some());
    let _ = session.drain_outbound_packets();

    let camera = IsometricCamera::new(1024, 768);
    let before_tick = session.sim.world.current_tick;
    let outcome = session.handle_combat_action(
        CombatAction::ShortcutUseItemByPage { slot: 4, page: 1 },
        &camera,
        None,
        None,
    );
    assert_eq!(outcome, CombatInputOutcome::QuickBarTriggered(4));
    // base 18 - 4 (timing_adjust) - 2 (attr[0x96]) = 12.
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            TYPE25_ID,
            before_tick,
            &session.sim.world.skill_mutex,
        ),
        12
    );
}
