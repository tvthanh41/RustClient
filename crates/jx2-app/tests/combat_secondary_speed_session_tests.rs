//! `TASK-13-21-02`: Seam test verifying `GameSession::request_cast` applies
//! `SecondarySpeedModifiers` from `S2cSkillModifierRecord` (`0x6e`) and
//! `S2cAttributeSetSync` (`0x70`).

use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::{compute_scaled_burst_or_ankylose_with_modifiers, CastDecision, CastTarget};
use jx2_protocol::combat::S2cSkillModifierRecord;
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, S2cAttributeSetSync, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const HOSTILE_NEAR_ID: u32 = 0x2001;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-13-21-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-13-21-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-13-21-02: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_session_packet(session: &mut GameSession, packet: &ServerPacket) -> bool {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    session.feed_network_frame(&bytes)
}

fn setup_session() -> GameSession {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: ACTIVE_CENTER.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    ));
    assert!(feed_session_packet(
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
        })),
    ));
    assert!(feed_session_packet(
        &mut session,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: HOSTILE_NEAR_ID,
            position: PackedNpcPosition {
                mps_x: (ACTIVE_MPS.0 + 32) as u32,
                mps_y: ACTIVE_MPS.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 0,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_byte: 0,
            camp: 2,
            name: "DummyTarget".to_string(),
            ..Default::default()
        })),
    ));
    session
}

#[test]
fn request_cast_applies_roster_and_attr_secondary_speed_modifiers() {
    const SKILL_ID: u16 = 1;
    let mut base_session = setup_session();
    let mut boosted_session = setup_session();

    base_session
        .sim
        .world
        .local_skills
        .apply_learned_level(SKILL_ID, 1);
    boosted_session
        .sim
        .world
        .local_skills
        .apply_learned_level(SKILL_ID, 1);

    // Override skill 1 timing row identically in both sessions so both burst and ankylose
    // are positive and non-zero, exercising skill_type != 0 and style1 not in {3, 7}.
    for session in [&mut base_session, &mut boosted_session] {
        let mut def = session
            .sim
            .world
            .skills
            .get(SKILL_ID)
            .copied()
            .expect("skill 1 def");
        def.skill_type = 1;
        def.style1 = 1;
        session.sim.world.skills.insert(def);

        let mut row = session
            .sim
            .world
            .skills
            .combat_row(SKILL_ID)
            .cloned()
            .expect("skill 1 combat row");
        row.burst_time = 40;
        row.burst_speed = 100;
        row.ankylose_time = 40;
        row.ankylose_speed = 100;
        row.lvl_set_script_raw.clear();
        session.sim.world.skills.insert_combat_row(SKILL_ID, row);
    }

    assert!(feed_session_packet(
        &mut boosted_session,
        &ServerPacket::SkillModifierSync(S2cSkillModifierRecord {
            skill_id: SKILL_ID as i16,
            field_0: 25,
            timing_adjust: 0,
            field_4: 0,
            field_6: 0,
            field_2: 50,
            completion_byte: 0,
            field_c: 0,
        }),
    ));
    let packed_slot = (u32::from(SKILL_ID) << 16) | 50;
    for (attr_id, value) in [
        (0x97u32, -25i32),
        (0xa2u32, 50i32),
        (0x153u32, packed_slot as i32),
    ] {
        assert!(feed_session_packet(
            &mut boosted_session,
            &ServerPacket::AttributeSetSync(S2cAttributeSetSync::new(
                LOCAL_PLAYER_ID,
                attr_id,
                value,
            )),
        ));
    }

    let local_key = boosted_session
        .sim
        .world
        .local_player
        .expect("local player bound");
    let boosted_mods = boosted_session
        .sim
        .world
        .secondary_speed_modifiers(local_key, SKILL_ID);
    assert_eq!(boosted_mods.player_skill_speed_bonus, 25);
    assert_eq!(boosted_mods.player_ankylose_speed_bonus, 50);
    assert_eq!(boosted_mods.attr_97_burst_slow, -25);
    assert_eq!(boosted_mods.attr_a2_ankylose_speed, 50);
    assert_eq!(boosted_mods.per_skill_speed_slots[0], packed_slot);

    let base_decision = base_session.request_cast(SKILL_ID, CastTarget::Entity(HOSTILE_NEAR_ID));
    let boosted_decision =
        boosted_session.request_cast(SKILL_ID, CastTarget::Entity(HOSTILE_NEAR_ID));
    assert!(matches!(base_decision, CastDecision::Admitted(_)));
    assert!(matches!(boosted_decision, CastDecision::Admitted(_)));

    let base_local_key = base_session.sim.world.local_player.expect("base local");
    let base_cast = base_session
        .sim
        .world
        .get(base_local_key)
        .expect("base entity")
        .active_cast
        .expect("base active_cast");
    let boosted_cast = boosted_session
        .sim
        .world
        .get(local_key)
        .expect("boosted entity")
        .active_cast
        .expect("boosted active_cast");

    let expected_boosted_burst = compute_scaled_burst_or_ankylose_with_modifiers(
        40,
        1,
        1,
        false,
        100,
        100,
        0,
        &boosted_mods,
    )
    .max(1);
    let expected_boosted_ankylose =
        compute_scaled_burst_or_ankylose_with_modifiers(40, 1, 1, true, 100, 100, 0, &boosted_mods)
            .max(0);

    assert_eq!(boosted_cast.release_frame, expected_boosted_burst as u32);
    assert_eq!(
        boosted_cast.total_frames,
        (expected_boosted_burst + expected_boosted_ankylose) as u32
    );
    assert!(boosted_cast.release_frame < base_cast.release_frame);
    assert!(boosted_cast.total_frames < base_cast.total_frames);
}
