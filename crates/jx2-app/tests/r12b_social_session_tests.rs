use std::path::Path;
use std::sync::Arc;

use jx2_app::{GameSession, MasterPrenticeAction};
use jx2_protocol::{
    C2sMasterPrentice, ClientPacket, ProtocolDispatcher, S2cMasterPrenticeSync, ServerPacket,
};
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
