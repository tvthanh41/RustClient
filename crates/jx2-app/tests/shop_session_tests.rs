use std::num::NonZeroU16;
use std::path::Path;
use std::sync::Arc;

use jx2_app::{scale_shop_silver_price, GameSession, ShopError, ShopRepairMode};
use jx2_item::{
    default_profile_rooms, EquipmentSlot, ItemKey, ShopCatalog, EQUIP_SLOT_COUNT, ROOM_BAG,
    ROOM_EQUIP, ROOM_STORAGE,
};
use jx2_nav::{MapRegionRect, ObstacleGrid};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sPlayerBuyCmd, C2sRepairItem, C2sSellItem, ClientPacket, ItemGridCoord, ProtocolDispatcher,
    S2cBagSilverSync, S2cItemDurabilitySync, S2cItemRemove, S2cItemSync, S2cSyncWorld,
    ServerPacket,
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
    assert_eq!(
        session.shop_catalog().map(ShopCatalog::shop_count),
        Some(170)
    );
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

fn player_normal_packet(player_id: u32, name: &str, bag_silver: i32) -> ServerPacket {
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

fn bind_local_player(session: &mut GameSession, player_id: u32, name: &str, bag_silver: i32) {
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
    feed_s2c(session, &player_normal_packet(player_id, name, bag_silver));
    let _ = session.drain_outbound_packets();
}

fn raw_open_sale_sync(shop_id: u16, price_rate: u16) -> Vec<u8> {
    let mut frame = vec![0x32, 0x00];
    frame.extend_from_slice(&shop_id.to_le_bytes());
    frame.extend_from_slice(&price_rate.to_le_bytes());
    frame
}

fn raw_identify_item_sync(item_dw_id: u32, param: u32) -> Vec<u8> {
    let mut frame = vec![0x43];
    frame.extend_from_slice(&item_dw_id.to_le_bytes());
    frame.extend_from_slice(&param.to_le_bytes());
    frame.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
    frame.extend_from_slice(&[1, 1, 1, 1, 1, 1]);
    frame
}

fn raw_open_store_box(box_state: u32) -> Vec<u8> {
    let mut frame = vec![0x32, 0x0e];
    frame.extend_from_slice(&box_state.to_le_bytes());
    frame
}

fn item_sync(
    item_id: u32,
    key: ItemKey,
    room: u8,
    x: u8,
    y: u8,
    cur_durability: u16,
    max_durability: u16,
) -> ServerPacket {
    let mut pkt = S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        0,
        ItemGridCoord::new(room, x, y),
    );
    pkt.cur_durability = cur_durability;
    pkt.max_durability = max_durability;
    ServerPacket::ItemSync(Box::new(pkt))
}

#[test]
fn identify_item_sync_does_not_open_shop_and_closed_shop_rejects_actions() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "MerchantTester", 50_000);

    // Raw S2C 0x43 (21B IdentifyItemSync) must NOT open the merchant shop.
    let identify = raw_identify_item_sync(777, 1);
    assert_eq!(identify.len(), 21);
    feed_raw_s2c(&mut session, &identify);

    let view = session.merchant_shop_view();
    assert!(!view.is_open);
    assert!(view.all_items.is_empty());
    assert!(view.page_items.is_empty());

    // Place a bag item so we verify NotOpen precedes item checks.
    let weapon_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    feed_s2c(
        &mut session,
        &item_sync(5001, weapon_key, ROOM_BAG, 0, 0, 20, 40),
    );

    assert_eq!(session.shop_buy(0, 1), Err(ShopError::NotOpen));
    assert_eq!(session.shop_sell(5001), Err(ShopError::NotOpen));
    assert_eq!(
        session.shop_repair(ROOM_BAG, 0, 0, ShopRepairMode::Normal),
        Err(ShopError::NotOpen)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn open_shop_buy_sell_repair_and_price_rate_coin_guard_flow() {
    let mut session = new_configured_session();
    // Shop 0 item 1 (`goods_id = 1`) has base price 312 copper.
    // At price_rate = 150, scaled unit price = floor(312 * 150 / 100) = 468 copper; 2 items = 936 copper.
    bind_local_player(&mut session, 1001, "Alice", 936);

    // 1. Out-of-range shop_id (>= 170) is ignored.
    feed_raw_s2c(&mut session, &raw_open_sale_sync(170, 100));
    assert!(!session.merchant_shop_view().is_open);

    // 2. S2C 0x32 sub 0x00 (shop_id=0, price_rate=100) opens shop 0.
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    let view_100 = session.merchant_shop_view();
    assert!(view_100.is_open);
    assert_eq!(view_100.shop_id, 0);
    assert_eq!(view_100.price_rate, 100);
    assert_eq!(view_100.all_items.len(), 37);
    assert_eq!(view_100.page_count, 4);
    assert_eq!(view_100.page_items.len(), 12);
    assert_eq!(view_100.all_items[0].base_price_copper, 8);
    assert_eq!(view_100.all_items[0].unit_price_copper, 8);
    assert_eq!(view_100.all_items[1].unit_price_copper, 312);
    assert!(!view_100.all_items[1].coin_guarded);

    // Pagination updates page_items cleanly and rejects out-of-range page.
    assert!(session.set_shop_active_page(3));
    assert!(!session.set_shop_active_page(4));
    assert_eq!(session.merchant_shop_view().page_items.len(), 1);

    // 3. Re-open with price_rate = 150 and verify scaling + silver pre-check + count bounds.
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 150));
    let view_150 = session.merchant_shop_view();
    assert_eq!(view_150.price_rate, 150);
    assert_eq!(
        view_150.all_items[1].unit_price_copper,
        scale_shop_silver_price(312, 150)
    );
    assert_eq!(view_150.all_items[1].unit_price_copper, 468);

    assert_eq!(session.shop_buy(1, 0), Err(ShopError::InvalidCount));
    assert_eq!(session.shop_buy(1, 1001), Err(ShopError::InvalidCount));
    assert_eq!(session.shop_buy(99, 1), Err(ShopError::ItemNotFound));
    assert_eq!(session.shop_buy(1, 3), Err(ShopError::InsufficientSilver));

    // Buy 2 units of buy_idx=1 (468 * 2 = 936 == bag_silver) -> emits C2S 0x27.
    let buy_pkt = session
        .shop_buy(1, 2)
        .expect("buy 2 units at 468 copper must emit C2S 0x27");
    assert_eq!(buy_pkt, C2sPlayerBuyCmd::for_bag(1, 2).unwrap());
    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound, vec![ClientPacket::PlayerBuyCmd(buy_pkt)]);
    let mut dispatcher = ProtocolDispatcher::new();
    let raw_buy = dispatcher.encode_c2s(&outbound[0]).unwrap();
    assert_eq!(
        raw_buy.as_ref(),
        &[0x27, 0x00, 0x00, ROOM_BAG, 0x01, 0x02, 0x00]
    );

    // Before S2C 0x31 + S2C 0x32/0x02, Bag and Silver remain unchanged.
    assert_eq!(session.silver_ledger().bag_silver(), 936);
    assert!(session.inventory().unwrap().item(7001).is_none());

    // Server confirms buy via S2C 0x31 + S2C 0x32 sub 0x02.
    let bought_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 2,
    };
    feed_s2c(
        &mut session,
        &item_sync(7001, bought_key, ROOM_BAG, 0, 0, 18, 40),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync { new_bag_silver: 0 }),
    );
    assert!(session.inventory().unwrap().item(7001).is_some());
    assert_eq!(session.silver_ledger().bag_silver(), 0);

    // 4. Repair item at (ROOM_BAG, 0, 0) -> C2S 0x26/0x0c -> S2C 0x44 + S2C 0x32/0x02.
    let repair_pkt = session
        .shop_repair(ROOM_BAG, 0, 0, ShopRepairMode::Normal)
        .expect("normal repair emits C2S 0x26/0x0c");
    assert_eq!(repair_pkt, C2sRepairItem::normal(ROOM_BAG, 0, 0).unwrap());
    let repair_outbound = session.drain_outbound_packets();
    assert_eq!(repair_outbound, vec![ClientPacket::RepairItem(repair_pkt)]);
    let raw_repair = dispatcher.encode_c2s(&repair_outbound[0]).unwrap();
    assert_eq!(
        raw_repair.as_ref(),
        &[0x26, 0x0c, 0x00, 0x00, ROOM_BAG, 0x00]
    );

    // Repair rejects empty cells and invalid/out-of-bounds rooms uniformly across all modes.
    assert_eq!(
        session.shop_repair(ROOM_BAG, 1, 0, ShopRepairMode::Normal),
        Err(ShopError::ItemNotFound)
    );
    assert_eq!(
        session.shop_repair(ROOM_EQUIP, 0, 0, ShopRepairMode::SpecialMode1),
        Err(ShopError::ItemNotFound)
    );
    assert_eq!(
        session.shop_repair(4, 0, 0, ShopRepairMode::SpecialMode2),
        Err(ShopError::InvalidLocation)
    );
    assert_eq!(
        session.shop_repair(ROOM_EQUIP, 1, 0, ShopRepairMode::SpecialMode3),
        Err(ShopError::InvalidLocation)
    );
    assert!(session.drain_outbound_packets().is_empty());

    // Sync an equipped item into (ROOM_EQUIP, 0, 0), then verify special repair modes 1..=4.
    feed_s2c(
        &mut session,
        &item_sync(7003, bought_key, ROOM_EQUIP, 0, 0, 18, 40),
    );
    for (mode, expected_sub, expected_flag) in [
        (ShopRepairMode::SpecialMode1, 0x10u8, 0u8),
        (ShopRepairMode::SpecialMode2, 0x11u8, 0u8),
        (ShopRepairMode::SpecialMode3, 0x12u8, 0u8),
        (ShopRepairMode::SpecialMode4, 0x11u8, 1u8),
    ] {
        let pkt = session
            .shop_repair(ROOM_EQUIP, 0, 0, mode)
            .expect("special repair mode emits");
        assert_eq!(pkt.sub_opcode, expected_sub);
        assert_eq!(pkt.mode_flag, expected_flag);
    }
    let _ = session.drain_outbound_packets();

    feed_s2c(
        &mut session,
        &ServerPacket::ItemDurabilitySync(S2cItemDurabilitySync {
            item_id: 7001,
            current: 40,
            maximum: 40,
        }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync {
            new_bag_silver: 100,
        }),
    );
    let repaired = session.inventory().unwrap().item(7001).unwrap();
    let details = repaired.item.details.as_ref().unwrap();
    assert_eq!(
        u16::from_le_bytes([details.fields[0x1c], details.fields[0x1d]]),
        40
    );
    assert_eq!(session.silver_ledger().bag_silver(), 100);

    // 5. Sell item 7001 -> C2S 0x26/0x04 -> S2C 0x32/0x01 + S2C 0x32/0x02.
    // Storage item must be rejected by shop_sell.
    feed_s2c(
        &mut session,
        &item_sync(7002, bought_key, ROOM_STORAGE, 0, 0, 30, 40),
    );
    assert_eq!(session.shop_sell(7002), Err(ShopError::ItemNotSellable));

    let sell_pkt = session
        .shop_sell(7001)
        .expect("selling bag item emits C2S 0x26/0x04");
    assert_eq!(sell_pkt, C2sSellItem::new(7001));
    let sell_outbound = session.drain_outbound_packets();
    assert_eq!(sell_outbound, vec![ClientPacket::SellItem(sell_pkt)]);
    let raw_sell = dispatcher.encode_c2s(&sell_outbound[0]).unwrap();
    assert_eq!(raw_sell.as_ref(), &[0x26, 0x04, 0x59, 0x1b, 0x00, 0x00]);

    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 7001 }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync {
            new_bag_silver: 256,
        }),
    );
    assert!(session.inventory().unwrap().item(7001).is_none());
    assert_eq!(session.silver_ledger().bag_silver(), 256);

    // 6. Per-item coin > 0 guard (`U-3`) on shop 52 (`Bạch Câu Hoàn`, coin = 1).
    feed_raw_s2c(&mut session, &raw_open_sale_sync(52, 100));
    let coin_view = session.merchant_shop_view();
    assert!(coin_view.is_open);
    assert_eq!(coin_view.shop_id, 52);
    assert!(coin_view.all_items[0].coin_guarded);
    assert_eq!(coin_view.all_items[0].coin, 1);
    assert_eq!(coin_view.all_items[0].unit_price_copper, 0);
    assert_eq!(
        session.shop_buy(0, 1),
        Err(ShopError::CoinCurrencyUnsupported)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn movement_map_change_storage_open_and_local_close_clear_shop_open_state() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Alice", 50_000);

    let center = RegionCoord::new(3, 3);
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(3, 3, 3, 3));
    grid.insert_raw_region(center, [[0u8; 32]; 16]);
    session.sim.world.obstacle_grid = Some(grid);

    // 1. Local close clears is_open without emitting a C2S packet.
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    assert!(session.merchant_shop_view().is_open);
    session.close_shop_local();
    assert!(!session.merchant_shop_view().is_open);
    assert!(session.drain_outbound_packets().is_empty());

    // 2. Click-to-move closes shop.
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    assert!(session.merchant_shop_view().is_open);
    let start_mps = (3 * 512 + 128, 3 * 1024 + 128);
    let camera = IsometricCamera::with_focus(start_mps.0, start_mps.1, 800, 600);
    let dest_screen = camera.world_to_screen(WorldMpsCoord::new_2d(start_mps.0 + 64, start_mps.1));
    assert!(session.request_click_move(&camera, dest_screen));
    assert!(!session.merchant_shop_view().is_open);
    let _ = session.drain_outbound_packets();

    // 3. Automove closes shop.
    session.sim.loop_rate += 100;
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    assert!(session.merchant_shop_view().is_open);
    assert!(matches!(
        session.request_automove((start_mps.0 + 128, start_mps.1)),
        Ok(true)
    ));
    assert!(!session.merchant_shop_view().is_open);
    let _ = session.drain_outbound_packets();

    // 4. Map change (S2C 0x22 SyncWorld) closes shop.
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    assert!(session.merchant_shop_view().is_open);
    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: center.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    assert!(!session.merchant_shop_view().is_open);
    assert!(session.drain_outbound_packets().is_empty());

    // 5. PlayerNormalSync (S2C 0x23) closes shop.
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    assert!(session.merchant_shop_view().is_open);
    feed_s2c(&mut session, &player_normal_packet(1001, "Alice", 50_000));
    assert!(!session.merchant_shop_view().is_open);
    assert!(session.drain_outbound_packets().is_empty());

    // 6. Opening storage (S2C 0x32 sub 0x0e) closes shop, and opening shop closes storage.
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    assert!(session.merchant_shop_view().is_open);
    feed_raw_s2c(&mut session, &raw_open_store_box(0x0002));
    assert!(!session.merchant_shop_view().is_open);
    assert!(session.storage_panel_view().is_open);
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    assert!(session.merchant_shop_view().is_open);
    assert!(!session.storage_panel_view().is_open);

    // 7. Also verify NonZeroU16 stack item sell/buy path compiles and uses ROOM_BAG cleanly.
    let stack_key = ItemKey {
        genre: 1,
        detail: 2,
        particular: 1,
    };
    let qty = NonZeroU16::new(5).unwrap().get();
    feed_s2c(
        &mut session,
        &item_sync(8001, stack_key, ROOM_BAG, 1, 0, qty, 999),
    );
    let pkt = session.shop_sell(8001).expect("sell stackable bag item");
    assert_eq!(pkt.item_id, 8001);
}
