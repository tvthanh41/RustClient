use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::npc::{S2cNpcDeathSync, S2cNpcTagValueSync};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, EncodePacket, PacketWriter, ProtocolDispatcher, S2cSyncWorld, ServerPacket,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    GlobalCombatFormulaConfig, NpcDoing, RegionCoord, WorldSimulation,
    NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 1001;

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

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn encode_c2s(pkt: &ClientPacket) -> Vec<u8> {
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer)
        .expect("C2S packet must encode cleanly");
    writer.freeze().to_vec()
}

fn feed_s2c(session: &mut GameSession, pkt: ServerPacket) {
    let frame = encode_s2c(&pkt);
    assert!(
        session.feed_network_frame(&frame),
        "S2C packet should be accepted by GameSession"
    );
}

fn setup_session_with_local_player(base_stats: [u16; 5], remain_points: i16) -> GameSession {
    let sim = WorldSimulation::new(real_vfs()).expect("world simulation init");
    let mut session = GameSession::new(sim);

    feed_s2c(
        &mut session,
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );

    feed_s2c(
        &mut session,
        ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
            figure: 0,
            level: 50,
            camp: 2,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: base_stats[0],
            stat_17: base_stats[1],
            stat_19: base_stats[2],
            stat_1b: base_stats[3],
            stat_1d: base_stats[4],
            field_1f: 500,
            life: 500,
            field_27: 300,
            mana: 300,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 128,
            map_y: 128,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "StatTester".to_string(),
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

    feed_s2c(
        &mut session,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x1a, remain_points as u16)],
        }),
    );

    session.drain_outbound_packets();
    session
}

fn send_tag(session: &mut GameSession, tag: u16, value: i16) {
    feed_s2c(
        session,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(tag, value as u16)],
        }),
    );
}

#[test]
fn sp1_request_add_property_emits_0x28_and_0x26_0x0e_without_mutating_confirmed_stats() {
    let mut session = setup_session_with_local_player([20, 15, 10, 12, 8], 5);

    let before = session
        .local_stat_allocation_state()
        .expect("local stat state should exist after S2C 0x23");
    assert_eq!(before.confirmed_remain_points, Some(5));
    assert_eq!(before.confirmed_base_stats, [20, 15, 10, 12, 8]);

    // Invalid inputs emit nothing and return false.
    assert!(!session.request_add_property([0, 0, 0, 0, 0]));
    assert!(!session.request_add_property([-1, 0, 0, 0, 0]));
    assert!(session.drain_outbound_packets().is_empty());

    // Valid Confirm dispatch: [2, 0, 0, 0, 0].
    assert!(session.request_add_property([2, 0, 0, 0, 0]));
    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 2);
    assert_eq!(
        encode_c2s(&packets[0]),
        vec![0x28, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(
        encode_c2s(&packets[1]),
        vec![0x26, 0x0e, 0x00, 0x00, 0x00, 0x00]
    );

    // Confirmed stats must NOT be mutated locally before S2C 0x34 arrives.
    let pending = session.local_stat_allocation_state().unwrap();
    assert_eq!(pending.confirmed_remain_points, Some(5));
    assert_eq!(pending.confirmed_base_stats, [20, 15, 10, 12, 8]);
    assert_eq!(pending.effective_stats, [20, 15, 10, 12, 8]);

    // Server confirms via S2C 0x34 tags 0x1a (remain=3), 0x2f (base Str=22), 0x34 (eff Str=27).
    send_tag(&mut session, 0x1a, 3);
    send_tag(&mut session, 0x2f, 22);
    send_tag(&mut session, 0x34, 27);

    let after = session.local_stat_allocation_state().unwrap();
    assert_eq!(after.confirmed_remain_points, Some(3));
    assert_eq!(after.confirmed_base_stats, [22, 15, 10, 12, 8]);
    assert_eq!(after.effective_stats, [27, 15, 10, 12, 8]);
}

#[test]
fn sr4_death_and_corpse_suppress_add_property_and_resync() {
    let sim = WorldSimulation::new(real_vfs()).expect("world simulation init");
    let mut disconnected = GameSession::new(sim);
    assert!(disconnected.local_stat_allocation_state().is_none());
    assert!(!disconnected.request_add_property([1, 0, 0, 0, 0]));
    assert!(!disconnected.request_stat_resync());
    assert!(disconnected.drain_outbound_packets().is_empty());

    let mut session = setup_session_with_local_player([20, 15, 10, 12, 8], 5);
    // Sanity check: resync works while alive.
    assert!(session.request_stat_resync());
    let alive_packets = session.drain_outbound_packets();
    assert_eq!(alive_packets.len(), 1);
    assert_eq!(
        encode_c2s(&alive_packets[0]),
        vec![0x26, 0x0e, 0x00, 0x00, 0x00, 0x00]
    );

    // Transition to Death (S2C 0x2a -> NpcDoing::Death).
    feed_s2c(
        &mut session,
        ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: LOCAL_PLAYER_ID,
            param: 0,
        }),
    );
    assert_eq!(
        session.local_stat_allocation_state().unwrap().doing,
        NpcDoing::Death
    );
    assert!(!session.request_add_property([1, 0, 0, 0, 0]));
    assert!(!session.request_stat_resync());
    assert!(session.drain_outbound_packets().is_empty());

    // Transition to Corpse (NpcDoing::Corpse).
    let local_key = session.sim.world.local_player.unwrap();
    session.sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Corpse;
    assert_eq!(
        session.local_stat_allocation_state().unwrap().doing,
        NpcDoing::Corpse
    );
    assert!(!session.request_add_property([1, 0, 0, 0, 0]));
    assert!(!session.request_stat_resync());
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn sr5_silent_server_rejection_keeps_authoritative_values_on_resync() {
    let mut session = setup_session_with_local_player([20, 15, 10, 12, 8], 5);

    assert!(session.request_add_property([1000, 0, 0, 0, 0]));
    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 2);
    assert_eq!(
        encode_c2s(&packets[0]),
        vec![0x28, 0xe8, 0x03, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(
        encode_c2s(&packets[1]),
        vec![0x26, 0x0e, 0x00, 0x00, 0x00, 0x00]
    );

    // Server silently rejects and S2C 0x34 resyncs unchanged authoritative values.
    send_tag(&mut session, 0x1a, 5);
    send_tag(&mut session, 0x2f, 20);
    send_tag(&mut session, 0x34, 20);

    let after = session.local_stat_allocation_state().unwrap();
    assert_eq!(after.confirmed_remain_points, Some(5));
    assert_eq!(after.confirmed_base_stats, [20, 15, 10, 12, 8]);
    assert_eq!(after.effective_stats, [20, 15, 10, 12, 8]);
}

#[test]
fn sr6_partial_slot_acceptance_reconciles_cleanly() {
    let mut session = setup_session_with_local_player([20, 15, 10, 12, 8], 3);

    // Client requests Str +2 and Vit +2 when server remain = 3.
    assert!(session.request_add_property([2, 2, 0, 0, 0]));
    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 2);
    assert_eq!(
        encode_c2s(&packets[0]),
        vec![0x28, 2, 0, 2, 0, 0, 0, 0, 0, 0, 0]
    );

    // Server commits Str +2 (remain -> 1) and silently drops Vit +2 (1 < 2).
    send_tag(&mut session, 0x1a, 1);
    send_tag(&mut session, 0x2f, 22);
    send_tag(&mut session, 0x30, 15);
    send_tag(&mut session, 0x34, 22);
    send_tag(&mut session, 0x35, 15);

    let after = session.local_stat_allocation_state().unwrap();
    assert_eq!(after.confirmed_remain_points, Some(1));
    assert_eq!(after.confirmed_base_stats, [22, 15, 10, 12, 8]);
    assert_eq!(after.effective_stats, [22, 15, 10, 12, 8]);
}

#[test]
fn session_exposes_combat_attributes_after_player_sync() {
    let sim = WorldSimulation::new(real_vfs()).expect("world simulation init");
    let before_sync = GameSession::new(sim);
    assert!(before_sync.local_combat_attributes().is_none());
    assert!(before_sync.local_next_level_exp().is_none());

    let base_stats = [20u16, 15, 10, 12, 8];
    let mut session = setup_session_with_local_player(base_stats, 5);
    let formula = session.sim.world.combat_formula;
    assert_ne!(
        formula,
        GlobalCombatFormulaConfig::default(),
        "real_vfs must apply shipped gblvar_cfg.ini formula coefficients"
    );

    let before_tags = session
        .local_combat_attributes()
        .expect("combat attributes should exist after S2C 0x23");
    assert_eq!(
        before_tags.walk_speed,
        session.sim.world.templates.player_walk_speed
    );
    assert_eq!(
        before_tags.run_speed,
        session.sim.world.templates.player_run_speed
    );
    let base_i32 = base_stats.map(i32::from);
    assert_eq!(before_tags.dodge, formula.dodge(0, 50, base_i32, 0));
    assert_eq!(before_tags.accuracy, formula.accuracy(0, 50, base_i32, 0));

    let effective = [50i32, 45, 40, 35, 30];
    let dodge_bonus = 25i32;
    let accuracy_bonus = 19i32;
    let walk_override = 11u8;
    let run_override = 17u8;
    assert_ne!(u16::from(walk_override), before_tags.walk_speed);
    assert_ne!(u16::from(run_override), before_tags.run_speed);

    feed_s2c(
        &mut session,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![
                (0x34, effective[0] as u16),
                (0x35, effective[1] as u16),
                (0x36, effective[2] as u16),
                (0x37, effective[3] as u16),
                (0x38, effective[4] as u16),
                (
                    0x2c,
                    (u16::from(run_override) << 8) | u16::from(walk_override),
                ),
                (0x3b, 7),
                (0x3d, (12u16 << 8) | 34u16),
                (0x3e, 120),
                (0x3f, 85),
                (0x72, 15),
                (0x73, 22),
                (0x82, 18),
                (0x83, 35),
                (0x84, 14),
                (0x85, 21),
                (0x86, dodge_bonus as u16),
                (0x87, accuracy_bonus as u16),
            ],
        }),
    );

    let stat_state = session.local_stat_allocation_state().unwrap();
    assert_eq!(stat_state.confirmed_base_stats, base_i32);
    assert_eq!(stat_state.effective_stats, effective);

    let attrs = session
        .local_combat_attributes()
        .expect("combat attributes should exist after S2C 0x23");
    let expected_dodge = formula.dodge(0, 50, effective, dodge_bonus);
    let expected_accuracy = formula.accuracy(0, 50, effective, accuracy_bonus);
    assert_eq!(attrs.dodge, expected_dodge);
    assert_eq!(attrs.accuracy, expected_accuracy);
    assert_ne!(attrs.dodge, formula.dodge(0, 50, base_i32, dodge_bonus));
    assert_ne!(
        attrs.accuracy,
        formula.accuracy(0, 50, base_i32, accuracy_bonus)
    );
    assert_ne!(attrs.dodge, formula.dodge(0, 50, effective, 0));
    assert_ne!(attrs.accuracy, formula.accuracy(0, 50, effective, 0));

    assert_eq!(attrs.fixed_damage, 7);
    assert_eq!(attrs.outer_def_pct, 12);
    assert_eq!(attrs.inner_def_pct, 34);
    assert_eq!(attrs.outer_def_flat, 120);
    assert_eq!(attrs.inner_def_flat, 85);
    assert_eq!(attrs.element_attack, [15, 0, 0, 0, 0]);
    assert_eq!(attrs.element_defend, [22, 0, 0, 0, 0]);
    assert_eq!(attrs.crit_rate, 18);
    assert_eq!(attrs.crit_dmg_bonus, 35);
    assert_eq!(attrs.crit_def, 14);
    assert_eq!(attrs.crit_dmg_red, 21);
    assert_eq!(attrs.walk_speed, u16::from(walk_override));
    assert_eq!(attrs.run_speed, u16::from(run_override));

    assert_eq!(
        session.local_next_level_exp(),
        session.sim.world.level_exp.next_level_exp(50, 0)
    );
    assert!(session.local_next_level_exp().is_some());
}
