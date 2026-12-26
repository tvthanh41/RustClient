use std::path::Path;
use std::sync::Arc;

use jx2_app::{CharmCatalog, FairCatalog, GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_data::TabDocument;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    ProtocolDispatcher, S2cPlayerAttrSync, S2cPlayerCharmSync, S2cPlayerSaveBlobSync,
    S2cSyncTaskValue, S2cSyncWorld, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn feed_s2c(session: &mut GameSession, pkt: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly");
    assert!(
        session.feed_network_frame(&frame),
        "S2C packet {:?} must apply cleanly",
        pkt.opcode()
    );
}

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

fn new_session(vfs: Arc<VirtualFileSystem>) -> GameSession {
    let sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    GameSession::new(sim)
}

fn bind_local_player(session: &mut GameSession, player_id: u32) {
    feed_s2c(
        session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        session,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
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
            name: "Hero".to_string(),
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
}

#[test]
fn momentum_and_collection_flow_through_feed_network_frame() {
    let mut session = new_session(real_vfs());
    bind_local_player(&mut session, 1001);
    session.drain_parity_s2c_events();

    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 0x32,
            value: 80,
        }),
    );
    assert_eq!(session.momentum(), 80);
    assert_eq!(
        session.drain_parity_s2c_events(),
        vec![ParityS2cEvent::MomentumChanged(80)]
    );

    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 0x32,
            value: 0,
        }),
    );
    assert_eq!(session.momentum(), 0);
    assert_eq!(
        session.drain_parity_s2c_events(),
        vec![ParityS2cEvent::MomentumChanged(0)]
    );

    // Duplicate 0 value must not emit a redundant notification.
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 0x32,
            value: 0,
        }),
    );
    assert_eq!(session.momentum(), 0);
    assert!(session.drain_parity_s2c_events().is_empty());

    let mut data = [0u8; 1024];
    data[..4].copy_from_slice(b"DATA");
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerSaveBlobSync(Box::new(S2cPlayerSaveBlobSync {
            category: 2,
            data_len: 4,
            data,
        })),
    );
    assert_eq!(session.collection_slot(2), Some(b"DATA".as_slice()));
}

#[test]
fn meridian_fair_and_charm_views_reflect_synced_state_and_synthetic_catalogs() {
    let mut session = new_session(real_vfs());
    bind_local_player(&mut session, 1002);

    let fair_catalog = FairCatalog::from_tabs(
        TabDocument::parse("Level\tName\n2\tFairLv2\n").unwrap(),
        TabDocument::parse("Star\tName\n3\tFairStar3\n").unwrap(),
    );
    let charm_catalog = CharmCatalog::from_tabs(
        TabDocument::parse("Level\tName\n7\tCharmLv7\n").unwrap(),
        TabDocument::parse("Type\tName\n7\tCharmRank7\n").unwrap(),
    );
    session.configure_progression_catalogs(fair_catalog, charm_catalog);

    for (task_id, value) in [
        (2933, 5),
        (2934, 1234),
        (2947, 1),
        (2948, 2),
        (2949, 3),
        (2950, 4),
        (3510, 2),
        (3230, 3),
    ] {
        feed_s2c(
            &mut session,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue { task_id, value }),
        );
    }

    feed_s2c(
        &mut session,
        &ServerPacket::PlayerCharmSync(S2cPlayerCharmSync {
            values: [10, 20, 30],
            reserved: [0; 8],
            charm: 60,
            tail_value: 7,
        }),
    );

    let meridian = session.meridian_view();
    assert_eq!(meridian.level, 5);
    assert_eq!(meridian.zhen_qi, 1234);
    assert_eq!(meridian.node_levels, [1, 2, 3, 4]);

    let fair = session.fair_view();
    assert_eq!(fair.state.level, 2);
    assert_eq!(fair.state.star, 3);
    assert_eq!(
        fair.level_row,
        Some(vec!["2".to_string(), "FairLv2".to_string()])
    );
    assert_eq!(
        fair.star_row,
        Some(vec!["3".to_string(), "FairStar3".to_string()])
    );
    assert_eq!(fair.fair_table_rows, 1);
    assert_eq!(fair.fair_star_table_rows, 1);

    let charm = session.charm_view();
    assert_eq!(charm.state.categories, [10, 20, 30, 0, 0]);
    assert_eq!(charm.state.total, 60);
    assert_eq!(charm.state.rank, 7);
    assert_eq!(
        charm.level_row,
        Some(vec!["7".to_string(), "CharmLv7".to_string()])
    );
    assert_eq!(
        charm.rank_row,
        Some(vec!["7".to_string(), "CharmRank7".to_string()])
    );
    assert_eq!(charm.level_table_rows, 1);
    assert_eq!(charm.rank_table_rows, 1);
}

#[test]
fn progression_emitters_queue_expected_c2s_wire_frames() {
    let mut session = new_session(real_vfs());
    session.send_meridian_node_action(4, 9);
    session.send_fair_action(11, 22);
    session.send_charm_action(0x59);

    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 3);

    let mut dispatcher = ProtocolDispatcher::new();
    let encoded: Vec<Vec<u8>> = packets
        .iter()
        .map(|pkt| {
            dispatcher
                .encode_c2s(pkt)
                .expect("C2S packet must encode")
                .to_vec()
        })
        .collect();

    assert_eq!(encoded[0], vec![0x26, 0x65, 9, 0, 4, 0]);
    assert_eq!(encoded[1], vec![0x55, 0x06, 11, 0, 0, 0, 22, 0, 0, 0]);
    assert_eq!(encoded[2], vec![0x26, 0x33, 0x59, 0, 0, 0]);
}

#[test]
fn fair_and_charm_catalogs_load_real_pak_tables() {
    let vfs = real_vfs();
    let mut session = new_session(Arc::clone(&vfs));
    session.configure_progression(&vfs);

    let fair = session.fair_view();
    assert!(fair.fair_table_rows > 0, "fair.txt must load non-empty");
    assert!(
        fair.fair_star_table_rows > 0,
        "fair_star.txt must load non-empty"
    );

    let charm = session.charm_view();
    assert!(
        charm.level_table_rows > 0,
        "charm_level.txt must load non-empty"
    );
    assert!(
        charm.rank_table_rows > 0,
        "charm_rank.txt must load non-empty"
    );
}
