use std::num::NonZeroU16;
use std::path::Path;
use std::sync::Arc;

use jx2_app::{
    ActiveNpcDialogView, GameSession, StorageBoxRequest, StorageError, StoreBoxFlags,
    BOX_STATE_HAS_PASSWORD, BOX_STATE_LOCK_FEATURE_ENABLED, BOX_STATE_LOCK_SLOT_1,
    STORAGE_DEFAULT_PAGES, STORAGE_MAX_PAGES, STORAGE_MIN_PAGES,
};
use jx2_item::{
    default_profile_rooms, EquipRequirements, EquipmentSlot, InventoryLocation, ItemKey,
    EQUIP_SLOT_COUNT, MAX_SILVER_COPPER, ROOM_BAG, ROOM_HAND, ROOM_STORAGE,
};
use jx2_nav::{MapRegionRect, ObstacleGrid};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    box_password_md5_hex, C2sBoxOperation, C2sExchangeMoney, C2sNotifyBig, C2sNotifyEnvelope,
    C2sPlayerMoveItem, C2sSeparateItem, ClientPacket, ItemGridCoord, ProtocolDispatcher,
    S2cExchangeMoney, S2cItemCountSync, S2cItemMoveRejected, S2cItemMoved, S2cItemSync,
    S2cPlayerShowChat, S2cStorageSilverSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn item_vfs() -> Arc<VirtualFileSystem> {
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

fn new_configured_session() -> GameSession {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    let slots: Vec<EquipmentSlot> = (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect();
    session
        .configure_items(&vfs, &default_profile_rooms(), &slots)
        .expect("configure_items must succeed");
    session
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

fn feed_raw_s2c(session: &mut GameSession, frame: &[u8]) {
    assert!(
        session.feed_network_frame(frame),
        "raw S2C frame must apply cleanly: {frame:02x?}"
    );
}

fn player_normal_packet(
    player_id: u32,
    name: &str,
    bag_silver: i32,
    storage_silver: i32,
) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 45,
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
        bag_silver,
        storage_silver,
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

fn bind_local_player(
    session: &mut GameSession,
    player_id: u32,
    name: &str,
    bag_silver: i32,
    storage_silver: i32,
) {
    let center = RegionCoord::new(3, 3);
    feed_s2c(
        session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: center.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        session,
        &player_normal_packet(player_id, name, bag_silver, storage_silver),
    );
}

fn item_sync(item_id: u32, key: ItemKey, room: u8, x: u8, y: u8, qty: u16) -> ServerPacket {
    let mut pkt = S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        0,
        ItemGridCoord::new(room, x, y),
    );
    pkt.cur_durability = qty;
    pkt.max_durability = 999;
    ServerPacket::ItemSync(Box::new(pkt))
}

fn raw_open_store_box(box_state: u32) -> Vec<u8> {
    let mut frame = vec![0x32, 0x0e];
    frame.extend_from_slice(&box_state.to_le_bytes());
    frame
}

fn raw_box_operation_sync(op_code: u8, box_state: u32, result_code: u32) -> Vec<u8> {
    let mut frame = vec![0x4b, op_code];
    frame.extend_from_slice(&box_state.to_le_bytes());
    frame.extend_from_slice(&result_code.to_le_bytes());
    frame
}

#[test]
fn login_emits_box_query_and_closed_storage_rejects_moves_splits_and_silver() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Alice", 250_000, 100_000);

    // World entry emits C2S 0x3c sub 0 query (130 B).
    let outbound = session.drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::BoxOperation(Box::new(
            C2sBoxOperation::query()
        ))]
    );
    let mut dispatcher = ProtocolDispatcher::new();
    let wire = dispatcher.encode_c2s(&outbound[0]).unwrap();
    assert_eq!(wire.len(), 130);
    assert_eq!(wire[0], 0x3c);
    assert_eq!(wire[1], 0x00);

    // Server replies S2C 0x4b(0, box_state, 0) while storage remains closed.
    let initial_state = BOX_STATE_LOCK_FEATURE_ENABLED | BOX_STATE_HAS_PASSWORD;
    feed_raw_s2c(&mut session, &raw_box_operation_sync(0, initial_state, 0));

    let view = session.storage_panel_view();
    assert!(!view.is_open);
    assert_eq!(view.box_state, initial_state);
    assert_eq!(view.unlocked_pages, STORAGE_DEFAULT_PAGES);
    assert_eq!(view.active_page, 0);
    assert_eq!(view.bag_silver, 250_000);
    assert_eq!(view.storage_silver, 100_000);
    assert!(view.has_password());
    assert!(view.is_lock_feature_enabled());
    assert_eq!(
        view.last_feedback
            .as_ref()
            .map(|f| (f.op_code, f.result_code, f.succeeded)),
        Some((0, 0, true))
    );

    let stack_key = ItemKey {
        genre: 1,
        detail: 2,
        particular: 1,
    };
    feed_s2c(
        &mut session,
        &item_sync(5001, stack_key, ROOM_BAG, 0, 0, 20),
    );
    feed_s2c(
        &mut session,
        &item_sync(5002, stack_key, ROOM_STORAGE, 1, 1, 10),
    );

    // While is_open == false, storage move, split, silver transfer, and direct ROOM_STORAGE move reject.
    assert_eq!(
        session.storage_move_item(
            5001,
            InventoryLocation {
                room: ROOM_STORAGE,
                x: 0,
                y: 0,
            },
            EquipRequirements::Met,
        ),
        Err(StorageError::NotOpen)
    );
    assert_eq!(
        session.storage_move_item(
            5002,
            InventoryLocation {
                room: ROOM_BAG,
                x: 1,
                y: 0,
            },
            EquipRequirements::Met,
        ),
        Err(StorageError::NotOpen)
    );
    assert!(!session.request_item_move(
        5001,
        InventoryLocation {
            room: ROOM_STORAGE,
            x: 0,
            y: 0,
        },
        EquipRequirements::Met,
    ));
    assert_eq!(
        session.storage_split_item(5002, 4),
        Err(StorageError::NotOpen)
    );
    assert!(!session.request_item_split(5002, 4));
    assert_eq!(
        session.storage_exchange_silver(ROOM_BAG, ROOM_STORAGE, 10_000),
        Err(StorageError::NotOpen)
    );
    assert_eq!(
        session.storage_exchange_silver(ROOM_STORAGE, ROOM_BAG, 10_000),
        Err(StorageError::NotOpen)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn open_storage_moves_splits_locked_pages_silver_exchange_and_box_operations() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Alice", 500_000, 100_000);
    let _ = session.drain_outbound_packets();

    let stack_key = ItemKey {
        genre: 1,
        detail: 2,
        particular: 1,
    };
    let weapon_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    feed_s2c(
        &mut session,
        &item_sync(6001, weapon_key, ROOM_BAG, 0, 0, 40),
    );
    feed_s2c(
        &mut session,
        &item_sync(6002, stack_key, ROOM_BAG, 1, 0, 30),
    );
    feed_s2c(
        &mut session,
        &item_sync(6003, weapon_key, ROOM_STORAGE, 2, 7, 40),
    );

    // 1. Raw S2C 0x32 sub 0x0e opens storage with box_state.
    feed_raw_s2c(
        &mut session,
        &raw_open_store_box(BOX_STATE_LOCK_FEATURE_ENABLED),
    );
    let view = session.storage_panel_view();
    assert!(view.is_open);
    assert_eq!(view.box_state, BOX_STATE_LOCK_FEATURE_ENABLED);
    assert_eq!(view.unlocked_pages, 2);
    assert!(view.page_items.is_empty());

    // Switching to page 1 projects item 6003 at (x=2, y=7, page=1, page_y=0); locked page 2 rejects.
    assert!(session.set_storage_active_page(1));
    assert!(!session.set_storage_active_page(2));
    let page1_view = session.storage_panel_view();
    assert_eq!(page1_view.active_page, 1);
    assert_eq!(page1_view.page_items.len(), 1);
    assert_eq!(page1_view.page_items[0].x, 2);
    assert_eq!(page1_view.page_items[0].y, 7);
    assert_eq!(page1_view.page_items[0].page, 1);
    assert_eq!(page1_view.page_items[0].page_y, 0);

    // 2. Reject move to locked page (page >= unlocked_pages => y >= 14).
    assert_eq!(
        session.storage_move_item(
            6001,
            InventoryLocation {
                room: ROOM_STORAGE,
                x: 0,
                y: 14,
            },
            EquipRequirements::Met,
        ),
        Err(StorageError::PageLocked)
    );
    assert!(!session.request_item_move(
        6001,
        InventoryLocation {
            room: ROOM_STORAGE,
            x: 4,
            y: 20,
        },
        EquipRequirements::Met,
    ));
    assert!(session.drain_outbound_packets().is_empty());

    // 3. Bag -> Storage move emits C2S 0x25; S2C 0x33/0x0b commits; S2C 0x32/0x16 clears pending move.
    session
        .storage_move_item(
            6001,
            InventoryLocation {
                room: ROOM_STORAGE,
                x: 1,
                y: 8,
            },
            EquipRequirements::Met,
        )
        .expect("Bag -> Storage move on page 1 must emit");
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::PlayerMoveItem(C2sPlayerMoveItem::new(
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            ItemGridCoord::new(ROOM_STORAGE, 1, 8),
        ))]
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoved(S2cItemMoved::new(
            6001,
            ItemGridCoord::new(ROOM_STORAGE, 1, 8),
        )),
    );
    assert_eq!(session.storage_panel_view().page_items.len(), 2);

    // Storage -> Bag move rejected by server (S2C 0x32 sub 0x16) preserves location and unlocks pending move.
    session
        .storage_move_item(
            6003,
            InventoryLocation {
                room: ROOM_BAG,
                x: 0,
                y: 0,
            },
            EquipRequirements::Met,
        )
        .expect("Storage -> Bag move must emit");
    let _ = session.drain_outbound_packets();
    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoveRejected(S2cItemMoveRejected { raw_value: 1 }),
    );
    assert_eq!(
        session.inventory().unwrap().item(6003).unwrap().location,
        InventoryLocation {
            room: ROOM_STORAGE,
            x: 2,
            y: 7,
        }
    );

    // Move item 6002 to Storage and split stack while open (C2S 0x40 -> S2C 0x31 + S2C 0x3b).
    session
        .storage_move_item(
            6002,
            InventoryLocation {
                room: ROOM_STORAGE,
                x: 0,
                y: 0,
            },
            EquipRequirements::Met,
        )
        .expect("move stack to storage");
    let _ = session.drain_outbound_packets();
    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoved(S2cItemMoved::new(
            6002,
            ItemGridCoord::new(ROOM_STORAGE, 0, 0),
        )),
    );
    session
        .storage_split_item(6002, 10)
        .expect("split stack in storage");
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::SeparateItem(C2sSeparateItem::new(
            ItemGridCoord::new(ROOM_STORAGE, 0, 0),
            10,
        ))]
    );
    feed_s2c(
        &mut session,
        &item_sync(6004, stack_key, ROOM_HAND, 0, 0, 10),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemCountSync(S2cItemCountSync::new(6002, 20)),
    );
    assert_eq!(
        session
            .inventory()
            .unwrap()
            .item(6002)
            .unwrap()
            .item
            .quantity(),
        NonZeroU16::new(20)
    );
    assert_eq!(
        session
            .inventory()
            .unwrap()
            .item(6004)
            .unwrap()
            .item
            .quantity(),
        NonZeroU16::new(10)
    );

    // 4. Silver deposit & withdraw (C2S 0x3b -> S2C 0x4a) and bounds checks.
    assert_eq!(
        session.storage_exchange_silver(ROOM_BAG, ROOM_STORAGE, 0),
        Err(StorageError::InvalidSilverAmount)
    );
    assert_eq!(
        session.storage_exchange_silver(ROOM_BAG, ROOM_STORAGE, 500_001),
        Err(StorageError::InvalidSilverAmount)
    );
    assert_eq!(
        session.storage_exchange_silver(ROOM_STORAGE, ROOM_BAG, 100_001),
        Err(StorageError::InvalidSilverAmount)
    );
    assert_eq!(
        session.storage_exchange_silver(ROOM_BAG, ROOM_BAG, 1_000),
        Err(StorageError::InvalidSilverRooms)
    );

    let deposit = session
        .storage_exchange_silver(ROOM_BAG, ROOM_STORAGE, 150_000)
        .expect("deposit 150_000");
    assert_eq!(
        deposit,
        C2sExchangeMoney::new(ROOM_BAG, ROOM_STORAGE, 150_000)
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::ExchangeMoney(deposit)]
    );
    // SilverLedger does not mutate until S2C 0x4a arrives.
    assert_eq!(session.silver_ledger().bag_silver(), 500_000);
    assert_eq!(session.silver_ledger().storage_silver(), 100_000);

    feed_s2c(
        &mut session,
        &ServerPacket::ExchangeMoney(S2cExchangeMoney::new(ROOM_BAG, ROOM_STORAGE, 150_000)),
    );
    assert_eq!(session.silver_ledger().bag_silver(), 350_000);
    assert_eq!(session.silver_ledger().storage_silver(), 250_000);

    let withdraw = session
        .storage_exchange_silver(ROOM_STORAGE, ROOM_BAG, 50_000)
        .expect("withdraw 50_000");
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::ExchangeMoney(withdraw)]
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ExchangeMoney(S2cExchangeMoney::new(ROOM_STORAGE, ROOM_BAG, 50_000)),
    );
    assert_eq!(session.silver_ledger().bag_silver(), 400_000);
    assert_eq!(session.silver_ledger().storage_silver(), 200_000);

    // Live S2C 0x32 sub 0x21 updates storage_silver and enforces MAX_SILVER_COPPER ceiling on deposit.
    feed_s2c(
        &mut session,
        &ServerPacket::StorageSilverSync(S2cStorageSilverSync::new(MAX_SILVER_COPPER - 1_000)),
    );
    assert_eq!(
        session.storage_exchange_silver(ROOM_BAG, ROOM_STORAGE, 1_001),
        Err(StorageError::InvalidSilverAmount)
    );

    // 5. BoxOperation C2S 0x3c -> S2C 0x4b updates box_state and status text.
    assert_eq!(
        session.storage_box_operation(StorageBoxRequest::SetPassword { password: "ab" }),
        Err(StorageError::InvalidPassword)
    );
    assert_eq!(
        session.storage_box_operation(StorageBoxRequest::SetPassword {
            password: "123456789"
        }),
        Err(StorageError::InvalidPassword)
    );

    let set_pw = session
        .storage_box_operation(StorageBoxRequest::SetPassword { password: "abc123" })
        .expect("valid password");
    let outbound_box = session.drain_outbound_packets();
    assert_eq!(
        outbound_box,
        vec![ClientPacket::BoxOperation(Box::new(set_pw))]
    );
    let expected_hex = box_password_md5_hex("abc123");
    assert_eq!(&set_pw.old_password_md5[..32], expected_hex.as_bytes());

    let locked_state =
        BOX_STATE_LOCK_FEATURE_ENABLED | BOX_STATE_HAS_PASSWORD | BOX_STATE_LOCK_SLOT_1;
    feed_raw_s2c(&mut session, &raw_box_operation_sync(1, locked_state, 0));
    let after_set = session.storage_panel_view();
    assert_eq!(after_set.box_state, locked_state);
    assert!(after_set.has_password());
    assert!(after_set.is_locked());
    let fb = after_set.last_feedback.expect("feedback recorded");
    assert_eq!(fb.op_code, 1);
    assert_eq!(fb.result_code, 0);
    assert!(fb.succeeded);
    assert_eq!(fb.text, "Storage password set.");

    // Non-zero result_code records error feedback and updates box_state.
    let lock_pkt = session
        .storage_box_operation(StorageBoxRequest::Lock {
            password: "wrong",
            lock_mask: 1,
        })
        .expect("lock op");
    assert_eq!(lock_pkt.op_code, C2sBoxOperation::OP_LOCK);
    let _ = session.drain_outbound_packets();
    feed_raw_s2c(&mut session, &raw_box_operation_sync(4, locked_state, 2));
    let fb_err = session
        .storage_panel_view()
        .last_feedback
        .expect("error feedback");
    assert_eq!(fb_err.op_code, 4);
    assert_eq!(fb_err.result_code, 2);
    assert!(!fb_err.succeeded);
    assert_eq!(fb_err.text, "Incorrect storage password.");

    for (op_code, result_code, expected_text) in [
        (1, 3, "A storage password is already set."),
        (1, 6, "Insufficient silver to set storage password."),
        (2, 4, "No storage password is set."),
        (3, 2, "Incorrect storage password."),
        (4, 3, "No storage password is set."),
        (4, 5, "No lock option selected."),
        (4, 6, "Insufficient silver to lock storage."),
        (5, 4, "No storage password is set."),
        (6, 6, "Insufficient silver to complete force-unlock."),
        (4, 4, "Storage operation 4 failed (code 4)."),
    ] {
        feed_raw_s2c(
            &mut session,
            &raw_box_operation_sync(op_code, locked_state, result_code),
        );
        let fb = session
            .storage_panel_view()
            .last_feedback
            .expect("feedback recorded");
        assert_eq!(fb.op_code, op_code);
        assert_eq!(fb.result_code, result_code);
        assert!(!fb.succeeded);
        assert_eq!(fb.text, expected_text);
    }

    // unlocked_pages clamping (2..=10).
    session.set_storage_unlocked_pages(1);
    assert_eq!(
        session.storage_panel_view().unlocked_pages,
        STORAGE_MIN_PAGES
    );
    session.set_storage_unlocked_pages(99);
    assert_eq!(
        session.storage_panel_view().unlocked_pages,
        STORAGE_MAX_PAGES
    );
    assert!(session.set_storage_active_page(9));
    session.set_storage_unlocked_pages(2);
    assert_eq!(session.storage_panel_view().active_page, 1);
}

#[test]
fn movement_map_change_and_local_close_clear_storage_open_state() {
    let mut session = new_configured_session();
    let center = RegionCoord::new(3, 3);
    bind_local_player(&mut session, 1001, "Alice", 50_000, 10_000);
    let _ = session.drain_outbound_packets();

    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(3, 3, 3, 3));
    grid.insert_raw_region(center, [[0u8; 32]; 16]);
    session.sim.world.obstacle_grid = Some(grid);

    // 1. Local close clears is_open without emitting any C2S packet.
    feed_raw_s2c(&mut session, &raw_open_store_box(0x0002));
    assert!(session.storage_panel_view().is_open);
    session.close_storage_local();
    assert!(!session.storage_panel_view().is_open);
    assert!(session.drain_outbound_packets().is_empty());

    // 2. Click-to-move clears is_open.
    feed_raw_s2c(&mut session, &raw_open_store_box(0x0002));
    assert!(session.storage_panel_view().is_open);
    let start_mps = (3 * 512 + 128, 3 * 1024 + 128);
    let camera = IsometricCamera::with_focus(start_mps.0, start_mps.1, 800, 600);
    let dest_screen = camera.world_to_screen(WorldMpsCoord::new_2d(start_mps.0 + 64, start_mps.1));
    assert!(session.request_click_move(&camera, dest_screen));
    assert!(!session.storage_panel_view().is_open);
    let _ = session.drain_outbound_packets();

    // 3. Automove clears is_open.
    session.sim.loop_rate += 100;
    feed_raw_s2c(&mut session, &raw_open_store_box(0x0002));
    assert!(session.storage_panel_view().is_open);
    assert!(matches!(
        session.request_automove((start_mps.0 + 128, start_mps.1)),
        Ok(true)
    ));
    assert!(!session.storage_panel_view().is_open);
    let _ = session.drain_outbound_packets();

    // 4. Map change (S2C 0x22 SyncWorld) clears is_open.
    feed_raw_s2c(&mut session, &raw_open_store_box(0x000a));
    assert!(session.storage_panel_view().is_open);
    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: center.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    assert!(!session.storage_panel_view().is_open);
    assert_eq!(session.storage_panel_view().box_state, 0x000a);
    assert!(session.drain_outbound_packets().is_empty());

    // 5. Same-role PlayerNormalSync clears is_open without re-emitting login query;
    //    role switch resets storage and emits a fresh C2S 0x3c sub 0 query.
    feed_raw_s2c(&mut session, &raw_open_store_box(0x000a));
    assert!(session.storage_panel_view().is_open);
    feed_s2c(
        &mut session,
        &player_normal_packet(1001, "Alice", 50_000, 10_000),
    );
    assert!(!session.storage_panel_view().is_open);
    assert!(session.drain_outbound_packets().is_empty());

    feed_raw_s2c(&mut session, &raw_open_store_box(0x000a));
    feed_s2c(
        &mut session,
        &player_normal_packet(2002, "Bob", 1_000, 2_000),
    );
    assert!(!session.storage_panel_view().is_open);
    assert_eq!(session.storage_panel_view().box_state, 0);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::BoxOperation(Box::new(
            C2sBoxOperation::query()
        ))]
    );
}

#[test]
fn npc_say_to_open_store_box_handoff_closes_dialog_and_opens_storage() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Alice", 50_000, 10_000);
    let _ = session.drain_outbound_packets();

    feed_s2c(
        &mut session,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x1122_3344,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Warehouse|Open box|Leave".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    assert!(matches!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Say { .. })
    ));

    let reply = session
        .npc_dialog_confirm_option(0)
        .expect("confirming option 0 must emit C2S 0x55/0x01");
    assert_eq!(
        reply,
        ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::say_select(
            0,
            0x1122_3344
        )))
    );

    // Also verify S2C 0x32/0x0e closes an active NPC dialog locally when it arrives.
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x1122_3344,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Warehouse|Open box|Leave".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
    );
    assert!(session.npc_dialog_view().is_some());

    feed_raw_s2c(&mut session, &raw_open_store_box(0));
    assert!(session.npc_dialog_view().is_none());
    assert!(session.storage_panel_view().is_open);
}

#[test]
fn all_seven_store_box_flags_decode_on_open_and_box_operation_sync() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Alice", 50_000, 10_000);
    let _ = session.drain_outbound_packets();

    let all_bits = StoreBoxFlags::BOX_LOCKED
        | StoreBoxFlags::EQUIP_LOCKED
        | StoreBoxFlags::PASSWORD_SET
        | StoreBoxFlags::PASSWORD_PENDING
        | StoreBoxFlags::GOLD_LOCKED
        | StoreBoxFlags::LOCK_L2
        | StoreBoxFlags::LOCK_L3;

    feed_raw_s2c(&mut session, &raw_open_store_box(all_bits));
    let open_flags = session.storage_panel_view().flags;
    assert_eq!(open_flags.bits(), all_bits);
    assert!(open_flags.is_box_locked());
    assert!(open_flags.is_equip_locked());
    assert!(open_flags.is_password_set());
    assert!(open_flags.is_password_pending());
    assert!(open_flags.is_gold_locked());
    assert!(open_flags.is_lock_l2());
    assert!(open_flags.is_lock_l3());

    for (bit, check) in [
        (
            StoreBoxFlags::BOX_LOCKED,
            StoreBoxFlags::is_box_locked as fn(StoreBoxFlags) -> bool,
        ),
        (StoreBoxFlags::EQUIP_LOCKED, StoreBoxFlags::is_equip_locked),
        (StoreBoxFlags::PASSWORD_SET, StoreBoxFlags::is_password_set),
        (
            StoreBoxFlags::PASSWORD_PENDING,
            StoreBoxFlags::is_password_pending,
        ),
        (StoreBoxFlags::GOLD_LOCKED, StoreBoxFlags::is_gold_locked),
        (StoreBoxFlags::LOCK_L2, StoreBoxFlags::is_lock_l2),
        (StoreBoxFlags::LOCK_L3, StoreBoxFlags::is_lock_l3),
    ] {
        feed_raw_s2c(&mut session, &raw_box_operation_sync(0, bit, 0));
        let flags = session.storage_panel_view().flags;
        assert_eq!(flags.bits(), bit);
        assert!(check(flags));
    }
}

#[test]
fn gold_locked_and_box_locked_block_silver_withdrawal_while_allowing_unlock() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Alice", 50_000, 20_000);
    let _ = session.drain_outbound_packets();

    feed_raw_s2c(
        &mut session,
        &raw_open_store_box(StoreBoxFlags::GOLD_LOCKED | StoreBoxFlags::PASSWORD_SET),
    );
    let gold_view = session.storage_panel_view();
    assert!(gold_view.has_password());
    assert!(gold_view.is_locked());
    assert!(!gold_view.flags.is_password_pending());
    assert_eq!(
        session.storage_exchange_silver(ROOM_STORAGE, ROOM_BAG, 1_000),
        Err(StorageError::SilverWithdrawLocked)
    );
    assert!(session
        .storage_exchange_silver(ROOM_BAG, ROOM_STORAGE, 1_000)
        .is_ok());
    let unlock = session
        .storage_box_operation(StorageBoxRequest::Unlock {
            password: "abc123",
            unlock_mask: 1,
        })
        .expect("unlock C2S 0x3c must remain allowed when GOLD_LOCKED");
    assert_eq!(unlock.op_code, C2sBoxOperation::OP_UNLOCK);
    let _ = session.drain_outbound_packets();

    feed_raw_s2c(
        &mut session,
        &raw_box_operation_sync(
            5,
            StoreBoxFlags::BOX_LOCKED | StoreBoxFlags::PASSWORD_SET,
            0,
        ),
    );
    assert_eq!(
        session.storage_exchange_silver(ROOM_STORAGE, ROOM_BAG, 1_000),
        Err(StorageError::SilverWithdrawLocked)
    );

    feed_raw_s2c(
        &mut session,
        &raw_box_operation_sync(5, StoreBoxFlags::PASSWORD_SET, 0),
    );
    assert!(session
        .storage_exchange_silver(ROOM_STORAGE, ROOM_BAG, 1_000)
        .is_ok());
}

#[test]
fn storage_session_sort_and_split_validation_enforce_lock_and_bounds() {
    use jx2_app::{StorageSessionState, StorageSplitRequest};
    use jx2_item::{
        default_profile_rooms, ConfirmedInventoryChange, InventoryLocation, InventoryState,
        ItemInstance, ItemKey, PlacementTarget, ROOM_BAG, ROOM_HAND, ROOM_STORAGE,
    };
    use jx2_protocol::ItemGridCoord;
    use std::num::NonZeroU16;

    let mut inv = InventoryState::new(&default_profile_rooms()).expect("rooms");
    let stack_key = ItemKey {
        genre: 2,
        detail: 1,
        particular: 5,
    };
    let equip_key = ItemKey {
        genre: 0,
        detail: 100,
        particular: 1,
    };
    inv.apply_confirmed_change(&[
        ConfirmedInventoryChange::Upsert {
            item: ItemInstance::new(10, stack_key, NonZeroU16::new(12), None, None).expect("stack"),
            target: PlacementTarget::Exact(InventoryLocation {
                room: ROOM_STORAGE,
                x: 4,
                y: 2,
            }),
        },
        ConfirmedInventoryChange::Upsert {
            item: ItemInstance::new(11, equip_key, None, None, None).expect("equip"),
            target: PlacementTarget::Exact(InventoryLocation {
                room: ROOM_STORAGE,
                x: 2,
                y: 3,
            }),
        },
        ConfirmedInventoryChange::Upsert {
            item: ItemInstance::new(12, stack_key, NonZeroU16::new(5), None, None)
                .expect("locked page"),
            target: PlacementTarget::Exact(InventoryLocation {
                room: ROOM_STORAGE,
                x: 0,
                y: 20,
            }),
        },
    ])
    .expect("seed storage");

    let mut storage = StorageSessionState::default();
    assert_eq!(storage.plan_storage_sort(&inv), Err(StorageError::NotOpen));
    assert_eq!(
        storage.validate_split(
            &inv,
            StorageSplitRequest {
                item_id: 10,
                split_count: 3
            }
        ),
        Err(StorageError::NotOpen)
    );

    // Locked storage rejects sort and split.
    storage.on_open_store_box(StoreBoxFlags::BOX_LOCKED);
    assert_eq!(
        storage.plan_storage_sort(&inv),
        Err(StorageError::InvalidMove)
    );
    assert_eq!(
        storage.validate_split(
            &inv,
            StorageSplitRequest {
                item_id: 10,
                split_count: 3
            }
        ),
        Err(StorageError::InvalidSplit)
    );

    // Unlocked storage sorts within unlocked pages (0..14) and splits stackable items.
    storage.on_open_store_box(0);
    let sort_plan = storage.plan_storage_sort(&inv).expect("sort plan");
    assert_eq!(
        sort_plan,
        vec![
            (
                11,
                InventoryLocation {
                    room: ROOM_STORAGE,
                    x: 0,
                    y: 0
                }
            ),
            (
                10,
                InventoryLocation {
                    room: ROOM_STORAGE,
                    x: 1,
                    y: 0
                }
            ),
        ]
    );

    let pkt = storage
        .validate_split(
            &inv,
            StorageSplitRequest {
                item_id: 10,
                split_count: 4,
            },
        )
        .expect("valid split");
    assert_eq!(
        pkt,
        C2sSeparateItem::new(
            ItemGridCoord {
                room: ROOM_STORAGE,
                x: 4,
                y: 2
            },
            4
        )
    );

    // Rejects genre == 0, invalid counts, locked page, and occupied hand.
    assert_eq!(
        storage.validate_split(
            &inv,
            StorageSplitRequest {
                item_id: 11,
                split_count: 1
            }
        ),
        Err(StorageError::InvalidSplit)
    );
    assert_eq!(
        storage.validate_split(
            &inv,
            StorageSplitRequest {
                item_id: 10,
                split_count: 0
            }
        ),
        Err(StorageError::InvalidSplit)
    );
    assert_eq!(
        storage.validate_split(
            &inv,
            StorageSplitRequest {
                item_id: 10,
                split_count: 12
            }
        ),
        Err(StorageError::InvalidSplit)
    );
    assert_eq!(
        storage.validate_split(
            &inv,
            StorageSplitRequest {
                item_id: 12,
                split_count: 2
            }
        ),
        Err(StorageError::PageLocked)
    );

    inv.apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
        item: ItemInstance::new(99, stack_key, NonZeroU16::new(1), None, None).expect("hand"),
        target: PlacementTarget::Exact(InventoryLocation {
            room: ROOM_HAND,
            x: 0,
            y: 0,
        }),
    }])
    .expect("occupy hand");
    assert_eq!(
        storage.validate_split(
            &inv,
            StorageSplitRequest {
                item_id: 10,
                split_count: 4
            }
        ),
        Err(StorageError::InvalidSplit)
    );
    let _ = ROOM_BAG;
}
