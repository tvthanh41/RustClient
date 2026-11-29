//! `TASK-13-16-01`: Integration tests for `QuickBarState` and
//! `GameSession::assign_quickbar` / `clear_quickbar` / `quickbar_page_views`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_combat::QuickBarSlotEntry;
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{C2sSetQuickBar, ClientPacket, ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-13-16-01: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-13-16-01: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-13-16-01: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn encode_c2s_frame(pkt: &ClientPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_c2s(pkt)
        .expect("C2S SetQuickBar packet must encode cleanly")
        .to_vec()
}

fn encode_s2c_frame(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly")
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

fn player_sync_packet(player_id: u32, name: &str) -> ServerPacket {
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
        map_x: 3 * 512 + 128,
        map_y: 3 * 1024 + 128,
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
    }))
}

#[test]
fn quickbar_assignment_and_clear_emit_existing_layout() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);

    // Out-of-bounds page or column returns None and emits nothing.
    assert_eq!(session.assign_quickbar(4, 0, 4, 0, 26), None);
    assert_eq!(session.assign_quickbar(0, 8, 4, 0, 26), None);
    assert_eq!(session.clear_quickbar(4, 0), None);
    assert_eq!(session.clear_quickbar(0, 8), None);
    assert!(session.quickbar_page_views(4).is_empty());
    assert!(session.drain_outbound_packets().is_empty());

    // Assign type-4 skill (ID 26) to page 0, col 2.
    let expected_assign = C2sSetQuickBar::new(2, 0, 4, 0, 26);
    assert_eq!(
        session.assign_quickbar(0, 2, 4, 0, 26),
        Some(expected_assign)
    );

    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound.len(), 1);
    assert_eq!(outbound[0], ClientPacket::SetQuickBar(expected_assign));
    let frame = encode_c2s_frame(&outbound[0]);
    assert_eq!(frame.len(), 9);
    assert_eq!(frame[0], 0x29);

    let views = session.quickbar_page_views(0);
    assert_eq!(views.len(), 8);
    assert_eq!(views[2].page, 0);
    assert_eq!(views[2].col, 2);
    assert_eq!(
        views[2].entry,
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 26,
        })
    );
    assert_eq!(views[2].cooldown_fraction, 0.0);

    // Replace slot (0, 2) with skill ID 42 and verify 6-of-12-tick cooldown == 0.5.
    let expected_replace = C2sSetQuickBar::new(2, 0, 4, 0, 42);
    assert_eq!(
        session.assign_quickbar(0, 2, 4, 0, 42),
        Some(expected_replace)
    );
    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound.len(), 1);
    assert_eq!(outbound[0], ClientPacket::SetQuickBar(expected_replace));
    let frame = encode_c2s_frame(&outbound[0]);
    assert_eq!(frame.len(), 9);
    assert_eq!(frame[0], 0x29);

    session.sim.loop_rate = 10;
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(42, 10, 0, 12, 0, 0);
    session.sim.loop_rate = 16;

    let views = session.quickbar_page_views(0);
    assert_eq!(
        views[2].entry,
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 42,
        })
    );
    assert!((views[2].cooldown_fraction - 0.5).abs() < f32::EPSILON);

    // Clear slot (0, 2) and verify type-0 9-byte 0x29 frame and cleared view.
    let expected_clear = C2sSetQuickBar::new(2, 0, 0, 0, 0);
    assert_eq!(session.clear_quickbar(0, 2), Some(expected_clear));
    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound.len(), 1);
    assert_eq!(outbound[0], ClientPacket::SetQuickBar(expected_clear));
    let frame = encode_c2s_frame(&outbound[0]);
    assert_eq!(frame.len(), 9);
    assert_eq!(frame[0], 0x29);

    let views = session.quickbar_page_views(0);
    assert_eq!(views[2].entry, None);
    assert_eq!(views[2].cooldown_fraction, 0.0);

    // assign_quickbar with entry_type == 0 normalizes non-zero sub_param/entry_id to clear payload.
    assert!(session.assign_quickbar(0, 5, 4, 0, 26).is_some());
    let _ = session.drain_outbound_packets();
    assert_eq!(
        session.assign_quickbar(0, 5, 0, 99, 12345),
        Some(C2sSetQuickBar::new(5, 0, 0, 0, 0))
    );
    let outbound = session.drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::SetQuickBar(C2sSetQuickBar::new(
            5, 0, 0, 0, 0
        ))]
    );
    assert_eq!(session.quickbar.get(0, 5), None);

    // Resetting session combat state clears all remaining slots.
    assert!(session.assign_quickbar(1, 0, 4, 0, 26).is_some());
    assert!(session.quickbar.get(1, 0).is_some());
    session.reset_session_combat_state();
    assert_eq!(session.quickbar.get(1, 0), None);
}

#[test]
fn quickbar_resets_on_sync_world_and_player_switch_but_preserves_same_owner_resync() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let center = RegionCoord::new(3, 3);

    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(100, center))));
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "HeroA"))));
    assert!(session.assign_quickbar(0, 1, 4, 0, 26).is_some());
    assert!(session.quickbar.get(0, 1).is_some());

    // Same-dw_id 0x23 re-sync preserves QuickBar slots.
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "HeroA"))));
    assert_eq!(
        session.quickbar.get(0, 1),
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 26,
        })
    );

    // Different-dw_id 0x23 replacement clears QuickBar slots.
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x2002, "HeroB"))));
    assert_eq!(session.quickbar.get(0, 1), None);

    // Re-assign and verify S2C 0x22 (SyncWorld -> ReconcileKind::ClearAll) clears QuickBar slots.
    assert!(session.assign_quickbar(2, 3, 4, 0, 42).is_some());
    assert!(session.quickbar.get(2, 3).is_some());
    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(101, center))));
    assert_eq!(session.quickbar.get(2, 3), None);
}
