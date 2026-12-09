use std::path::Path;
use std::sync::Arc;

use jx2_app::{GameSession, TcpFrameSummary};
use jx2_item::{default_profile_rooms, EquipmentSlot, EQUIP_SLOT_COUNT};
use jx2_protocol::ClientPacket;
use jx2_social::ChatMessageSource;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ENTER_WORLD_FRAME1: &[u8] =
    include_bytes!("../../jx2-protocol/tests/fixtures/enter_world_frame1.bin");
const ENTER_WORLD_FRAME2: &[u8] =
    include_bytes!("../../jx2-protocol/tests/fixtures/enter_world_frame2.bin");

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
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

fn all_equipment_slots() -> Vec<EquipmentSlot> {
    (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect()
}

fn configured_session() -> GameSession {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = all_equipment_slots();
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    session
}

#[test]
fn enter_world_frame1_and_frame2_demux_sync_world_items_and_sync_end() {
    let mut session = configured_session();
    assert!(!session.sync_end_received());
    assert_eq!(session.last_sync_time_tick(), None);

    let summary1: TcpFrameSummary = session.feed_tcp_frame(ENTER_WORLD_FRAME1);
    assert_eq!(summary1.packets_split, 41);
    assert_eq!(summary1.unconsumed_bytes, 0);
    assert_eq!(summary1.packets_failed, 0);
    assert_eq!(summary1.packets_handled, 41);
    assert!(!summary1.saw_sync_end);
    assert!(!session.sync_end_received());

    let local_key = session
        .sim
        .world
        .local_player
        .expect("local_player must be spawned from enter_world_frame1");
    let local_entity = session
        .sim
        .world
        .get(local_key)
        .expect("local_player entity must exist");
    assert_eq!(local_entity.dw_id, 0x0000_b52e);
    assert_eq!(session.sim.world.subworld.subworld_id, 200);

    let inventory = session
        .inventory()
        .expect("inventory must be configured before feeding frame1");
    let rooms = default_profile_rooms();
    let total_items: usize = rooms
        .iter()
        .filter_map(|spec| inventory.room_view(spec.room))
        .map(|view| view.cells.iter().filter(|cell| cell.is_some()).count())
        .sum();
    assert_eq!(
        total_items, 7,
        "7 ItemSync (0x31) subpackets in enter_world_frame1 must populate 7 inventory items"
    );

    let frame1_outbound = session.drain_outbound_packets();
    assert!(
        !frame1_outbound
            .iter()
            .any(|pkt| matches!(pkt, ClientPacket::SyncEnd)),
        "ClientPacket::SyncEnd must not be queued before S2C 0x21"
    );

    let summary2 = session.feed_tcp_frame(ENTER_WORLD_FRAME2);
    assert_eq!(summary2.packets_split, 1);
    assert_eq!(summary2.packets_handled, 1);
    assert_eq!(summary2.packets_failed, 0);
    assert_eq!(summary2.unconsumed_bytes, 0);
    assert!(summary2.saw_sync_end);
    assert!(session.sync_end_received());

    let frame2_outbound = session.drain_outbound_packets();
    assert_eq!(frame2_outbound.len(), 39);
    assert_eq!(frame2_outbound[0], ClientPacket::SyncEnd);
}

#[test]
fn sync_time_records_echoed_client_tick() {
    let mut session = configured_session();
    assert_eq!(session.last_sync_time_tick(), None);

    let mut sync_time_frame = [0u8; 9];
    sync_time_frame[0] = 0x20;
    sync_time_frame[1..5].copy_from_slice(&12345u32.to_le_bytes());

    let summary = session.feed_tcp_frame(&sync_time_frame);
    assert_eq!(summary.packets_split, 1);
    assert_eq!(summary.packets_handled, 1);
    assert_eq!(summary.packets_failed, 0);
    assert!(!summary.saw_sync_end);
    assert_eq!(summary.unconsumed_bytes, 0);
    assert_eq!(session.last_sync_time_tick(), Some(12345));
}

#[test]
fn push_system_message_appends_to_chat_view() {
    let mut session = configured_session();
    session.push_system_message("Disconnected: test");

    let view = session.chat_view();
    assert!(
        view.messages.iter().any(|msg| {
            msg.source == ChatMessageSource::System && msg.text == "Disconnected: test"
        }),
        "chat_view must contain the pushed system message, got: {:?}",
        view.messages
    );
}
