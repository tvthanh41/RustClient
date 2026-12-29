use std::path::Path;
use std::sync::Arc;

use jx2_app::{
    GameSession, GameSessionParityExt, IncomingInteractiveRequest, InteractiveSessionState,
    MasterPrenticeAction, ParityS2cEvent,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sInteractiveApply, C2sInteractiveClean, C2sInteractiveReply, C2sMasterPrentice, ClientPacket,
    ProtocolDispatcher, S2cInteractiveCleanSync, S2cInteractiveFlagSync, S2cInteractiveRequest,
    S2cInteractiveResponse, S2cMasterPrenticeSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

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

fn new_session() -> GameSession {
    let sim = WorldSimulation::new(real_vfs()).expect("world simulation init");
    GameSession::new(sim)
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn feed_master_prentice(session: &mut GameSession, sync: S2cMasterPrenticeSync) {
    let frame = encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(sync)));
    assert!(session.feed_network_frame(&frame));
}

#[test]
fn master_prentice_control_and_incremental_updates_track_epochs_and_counters() {
    let mut session = new_session();
    assert_eq!(session.master_prentice_control_epoch(), 0);

    feed_master_prentice(
        &mut session,
        S2cMasterPrenticeSync::Control {
            control_kind: 0x0d,
            payload: vec![1, 2, 3],
        },
    );
    assert_eq!(session.master_prentice_control_epoch(), 1);
    assert_eq!(
        session.master_prentice_last_control_event(),
        Some((0x0d, &[1, 2, 3][..]))
    );
    let state = session.master_prentice_state().expect("mp state");
    assert_eq!(state.control_refresh_count, 1);

    feed_master_prentice(
        &mut session,
        S2cMasterPrenticeSync::Control {
            control_kind: 0x15,
            payload: vec![],
        },
    );
    assert_eq!(session.master_prentice_control_epoch(), 1);
    let state = session.master_prentice_state().expect("mp state");
    assert_eq!(state.unknown_sub_count, 1);
    assert_eq!(state.last_unknown_sub, Some(0x15));

    feed_master_prentice(
        &mut session,
        S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x0c,
            payload: vec![9, 8],
        },
    );
    assert_eq!(
        session.master_prentice_last_incremental_event(),
        Some((0x0c, &[9, 8][..]))
    );
    let state = session.master_prentice_state().expect("mp state");
    assert_eq!(state.incremental_update_count, 1);
    assert_eq!(state.unknown_sub_count, 1);

    feed_master_prentice(
        &mut session,
        S2cMasterPrenticeSync::UnknownSub {
            sub_cmd: 0x99,
            payload: vec![],
        },
    );
    let state = session.master_prentice_state().expect("mp state");
    assert_eq!(state.unknown_sub_count, 2);
    assert_eq!(state.last_unknown_sub, Some(0x99));

    session.clear_master_prentice();
    assert_eq!(session.master_prentice_control_epoch(), 2);
    assert!(session.master_prentice_state().is_none());
}

#[test]
fn master_prentice_action_emitters_cover_all_15_c2s_0x57_subs() {
    let mut session = new_session();

    let cases = [
        (
            MasterPrenticeAction::Relay00 { param: 11 },
            C2sMasterPrentice::relay_00(11),
        ),
        (
            MasterPrenticeAction::Relay01 { param: 22, flag: 3 },
            C2sMasterPrentice::relay_01(22, 3),
        ),
        (
            MasterPrenticeAction::Relay02 {
                name: "Alpha".to_owned(),
            },
            C2sMasterPrentice::relay_02("Alpha"),
        ),
        (MasterPrenticeAction::Relay03, C2sMasterPrentice::relay_03()),
        (
            MasterPrenticeAction::Relay04 { param: 44 },
            C2sMasterPrentice::relay_04(44),
        ),
        (MasterPrenticeAction::Relay05, C2sMasterPrentice::relay_05()),
        (
            MasterPrenticeAction::ChangeWords {
                words: "Words".to_owned(),
            },
            C2sMasterPrentice::change_words("Words"),
        ),
        (
            MasterPrenticeAction::MasterTransfer {
                name: "Beta".to_owned(),
            },
            C2sMasterPrentice::master_transfer("Beta"),
        ),
        (
            MasterPrenticeAction::MasterLalala {
                name: "Gamma".to_owned(),
            },
            C2sMasterPrentice::master_lalala("Gamma"),
        ),
        (
            MasterPrenticeAction::PrenticeTransfer {
                name: "Delta".to_owned(),
            },
            C2sMasterPrentice::prentice_transfer("Delta"),
        ),
        (
            MasterPrenticeAction::Relay0a {
                name: "Eps".to_owned(),
                param: 101,
            },
            C2sMasterPrentice::relay_0a("Eps", 101),
        ),
        (
            MasterPrenticeAction::Relay0c {
                name: "Zeta".to_owned(),
                param: 121,
            },
            C2sMasterPrentice::relay_0c("Zeta", 121),
        ),
        (
            MasterPrenticeAction::Relay0d {
                name: "Eta".to_owned(),
                param: 131,
            },
            C2sMasterPrentice::relay_0d("Eta", 131),
        ),
        (
            MasterPrenticeAction::QueryTree,
            C2sMasterPrentice::query_tree(),
        ),
    ];

    for (action, expected) in cases {
        let _ = session.drain_outbound_packets();
        assert!(session.request_master_prentice_action(action));
        assert_eq!(
            session.drain_outbound_packets(),
            vec![ClientPacket::MasterPrentice(expected)]
        );
    }

    let _ = session.drain_outbound_packets();
    assert!(!session.request_master_prentice_action(MasterPrenticeAction::ServerNoOp));
    assert!(session.drain_outbound_packets().is_empty());
}

fn send_player_normal_sync(session: &mut GameSession, player_id: u32, name: &str) {
    let frame = encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
        S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 2,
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
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: name.to_string(),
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
        },
    )));
    assert!(session.feed_network_frame(&frame));
}

fn bind_local_player(session: &mut GameSession, player_id: u32, name: &str) {
    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    }));
    assert!(session.feed_network_frame(&sync_world));
    send_player_normal_sync(session, player_id, name);
    let _ = session.drain_outbound_packets();
}

#[test]
fn interactive_handshake_apply_request_reply_response_clean_and_parity_events() {
    let mut session = new_session();

    assert!(!session.apply_interactive_action(4, 0));
    assert!(session.drain_outbound_packets().is_empty());

    assert!(session.apply_interactive_action(4, 2002));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::InteractiveApply(C2sInteractiveApply {
            kind: 4,
            target_id: 2002,
        })]
    );

    let req1 = S2cInteractiveRequest {
        action_id: 4,
        requester_id: 2002,
    };
    assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::InteractiveRequest(req1))));
    assert_eq!(
        session.interactive_request_view(),
        Some(IncomingInteractiveRequest {
            action_id: 4,
            requester_id: 2002,
        })
    );

    assert!(session.reply_interactive_request(true));
    assert_eq!(session.interactive_request_view(), None);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::InteractiveReply(C2sInteractiveReply {
            reply: 1,
            target_id: 2002,
        })]
    );

    assert!(!session.reply_interactive_request(false));
    assert!(session.drain_outbound_packets().is_empty());

    let req2 = S2cInteractiveRequest {
        action_id: 2,
        requester_id: 3003,
    };
    assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::InteractiveRequest(req2))));
    assert!(session.reply_interactive_request(false));
    assert_eq!(session.interactive_request_view(), None);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::InteractiveReply(C2sInteractiveReply {
            reply: 0,
            target_id: 3003,
        })]
    );

    let resp = S2cInteractiveResponse {
        action_id: 4,
        requester_id: 2002,
        target_id: 1001,
        reply: 1,
    };
    assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::InteractiveResponse(resp))));
    assert_eq!(
        session.interactive_state().active_pair,
        Some((2002, 1001, 4))
    );
    assert_eq!(
        session
            .interactive_state()
            .last_response
            .map(|r| r.action_id),
        Some(4)
    );

    let clean_sync = S2cInteractiveCleanSync {
        id1: 2002,
        id2: 1001,
    };
    assert!(
        session.feed_network_frame(&encode_s2c(&ServerPacket::InteractiveCleanSync(clean_sync)))
    );
    assert_eq!(session.interactive_state().active_pair, None);

    assert!(session.cancel_interactive_request());
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::InteractiveClean(C2sInteractiveClean)]
    );

    assert_eq!(
        session.drain_parity_s2c_events(),
        vec![
            ParityS2cEvent::InteractiveRequest(req1),
            ParityS2cEvent::InteractiveRequest(req2),
            ParityS2cEvent::InteractiveResponse(resp),
            ParityS2cEvent::InteractiveCleanSync(clean_sync),
        ]
    );
}

#[test]
fn interactive_flag_sync_toggles_npc_flag_0x20000000_preserving_other_bits() {
    let mut session = new_session();
    bind_local_player(&mut session, 1001, "Hero");

    let key = session
        .sim
        .world
        .get_by_dw_id(1001)
        .expect("local player entity key");
    session
        .sim
        .world
        .get_mut(key)
        .expect("local player entity")
        .entity_flags = 0x0000_4000;
    let _ = session.drain_parity_s2c_events();

    let flag_on = S2cInteractiveFlagSync {
        entity_id: 1001,
        flag_val: 1,
    };
    assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::InteractiveFlagSync(flag_on))));
    assert_eq!(
        session.sim.world.get_mut(key).unwrap().entity_flags,
        0x2000_4000
    );
    assert_eq!(session.interactive_state().last_flag_sync, Some(flag_on));
    assert_eq!(
        session.drain_parity_s2c_events(),
        vec![ParityS2cEvent::InteractiveFlagSync(flag_on)]
    );

    let flag_off = S2cInteractiveFlagSync {
        entity_id: 1001,
        flag_val: 0,
    };
    assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::InteractiveFlagSync(flag_off))));
    assert_eq!(
        session.sim.world.get_mut(key).unwrap().entity_flags,
        0x0000_4000
    );
}

#[test]
fn interactive_state_resets_on_role_switch() {
    let mut session = new_session();
    bind_local_player(&mut session, 1001, "HeroA");

    let resp = S2cInteractiveResponse {
        action_id: 4,
        requester_id: 2002,
        target_id: 1001,
        reply: 1,
    };
    let req = S2cInteractiveRequest {
        action_id: 2,
        requester_id: 3003,
    };
    let flag_sync = S2cInteractiveFlagSync {
        entity_id: 1001,
        flag_val: 1,
    };
    assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::InteractiveResponse(resp))));
    assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::InteractiveRequest(req))));
    assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::InteractiveFlagSync(flag_sync))));

    let state = session.interactive_state();
    assert!(state.pending_request.is_some());
    assert!(state.active_pair.is_some());
    assert!(state.last_response.is_some());
    assert!(state.last_flag_sync.is_some());

    send_player_normal_sync(&mut session, 1002, "HeroB");

    assert!(session.interactive_request_view().is_none());
    assert_eq!(
        *session.interactive_state(),
        InteractiveSessionState::default()
    );
}
