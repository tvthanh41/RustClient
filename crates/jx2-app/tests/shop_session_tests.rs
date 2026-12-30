use std::num::NonZeroU16;
use std::path::Path;
use std::sync::Arc;

use jx2_app::{
    can_repair_item, estimate_sell_price, scale_shop_silver_price, CoinShopError, GameSession,
    GameSessionParityExt, ParityS2cEvent, SellQuote, ShopError, ShopRepairMode,
};
use jx2_item::{
    default_profile_rooms, EquipmentSlot, IbShopCatalog, ItemKey, ShopCatalog, EQUIP_SLOT_COUNT,
    ROOM_BAG, ROOM_EQUIP, ROOM_STORAGE, VIP_CARD_ACTIVATE_TIME_TASK_ID, VIP_CARD_ID_TASK_ID,
    VIP_CARD_MONTHLY_YM_TASK_ID,
};
use jx2_nav::{MapRegionRect, ObstacleGrid};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotify, C2sNotifyBig, C2sNotifyEnvelope, C2sPlayerBuyCmd, C2sRepairItem, C2sSellItem,
    ClientPacket, IbShopWireComponent, ItemGridCoord, ProtocolDispatcher, S2cBagSilverSync,
    S2cIbShopPageEntry, S2cIbShopPageSync, S2cIbShopSortEntry, S2cIbShopSortListSync,
    S2cItemDurabilitySync, S2cItemRemove, S2cItemSessionReset, S2cItemSync, S2cNpcTagValueSync,
    S2cOpenIbShopSync, S2cPlayerShowChat, S2cSyncTaskValue, S2cSyncWorld, ServerPacket,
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
        session.shop_repair(10, 0, 0, ShopRepairMode::SpecialMode2),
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

    // 6. Shop 52 charges one bag coin per item.
    feed_raw_s2c(&mut session, &raw_open_sale_sync(52, 100));
    let coin_view = session.merchant_shop_view();
    assert!(coin_view.is_open);
    assert_eq!(coin_view.shop_id, 52);
    assert!(coin_view.all_items[0].coin_guarded);
    assert_eq!(coin_view.all_items[0].coin, 1);
    assert_eq!(coin_view.all_items[0].unit_price_copper, 0);
    assert_eq!(session.shop_buy(0, 1), Err(ShopError::InsufficientCoins));
    assert!(session.drain_outbound_packets().is_empty());

    feed_s2c(
        &mut session,
        &item_sync(
            7101,
            ItemKey {
                genre: 2,
                detail: 1,
                particular: 198,
            },
            ROOM_BAG,
            0,
            1,
            3,
            999,
        ),
    );
    assert_eq!(session.shop_buy(0, 4), Err(ShopError::InsufficientCoins));
    let expected = C2sPlayerBuyCmd::for_bag(0, 2).unwrap();
    assert_eq!(session.shop_buy(0, 2), Ok(expected));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::PlayerBuyCmd(expected)]
    );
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

#[test]
fn estimate_sell_price_and_shop_sell_quote_match_server_formula() {
    // 1. Damaged silver item with cess_permille = 50 (5.0%):
    //    scaled = (1000 * 50) / 100 = 500; base_sell = 500 / 2 = 250;
    //    tax = trunc(0.05 * 250) = 12; net = 238.
    assert_eq!(
        estimate_sell_price(1000, 0, false, false, false, 50, 100, 50),
        SellQuote {
            gross_copper: 250,
            tax_copper: 12,
            net_copper: 238,
            is_coin_override: false,
            sellable: true,
        }
    );

    // Overflow-safe path (base_price / 5 > max_dur):
    // base_price = 100_000, max_dur = 100, cur_dur = 37 => (100_000 / 100) * 37 = 37_000;
    // / 2 = 18_500; cess = 50 => tax = 925; net = 17_575.
    assert_eq!(
        estimate_sell_price(100_000, 0, false, false, false, 37, 100, 50),
        SellQuote {
            gross_copper: 18_500,
            tax_copper: 925,
            net_copper: 17_575,
            is_coin_override: false,
            sellable: true,
        }
    );

    // full_refund_flag skips `/ 2`, skip_durability_and_half skips durability + `/ 2`, max_dur == 0 yields 0.
    assert_eq!(
        estimate_sell_price(1000, 0, false, false, true, 50, 100, 0).gross_copper,
        500
    );
    assert_eq!(
        estimate_sell_price(1000, 0, false, true, false, 0, 0, 0).gross_copper,
        1000
    );
    assert_eq!(
        estimate_sell_price(1000, 0, false, false, false, 0, 0, 0).gross_copper,
        0
    );

    // 2. Coin-override item bypasses GetBaseSellPrice and has tax = 0.
    assert_eq!(
        estimate_sell_price(1000, 25, false, false, false, 10, 100, 50),
        SellQuote {
            gross_copper: 25,
            tax_copper: 0,
            net_copper: 25,
            is_coin_override: true,
            sellable: true,
        }
    );

    // 3. Unsellable item (!CanOperate(1)) returns sellable: false and 0s.
    assert_eq!(
        estimate_sell_price(1000, 25, true, false, false, 100, 100, 50),
        SellQuote {
            gross_copper: 0,
            tax_copper: 0,
            net_copper: 0,
            is_coin_override: false,
            sellable: false,
        }
    );

    // 4. GameSession::shop_sell_quote & set_shop_cess_permille:
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "QuoteTester", 50_000);
    assert_eq!(session.shop_sell_quote(9999), None);

    let (equip_key, equip_base) = (0u16..170)
        .filter_map(|shop_id| session.shop_catalog()?.shop_items(shop_id))
        .flatten()
        .find_map(|entry| {
            let key = entry.item_key();
            if key.genre != 0 {
                return None;
            }
            let price = session.item_catalog()?.get(key)?.price()?;
            let price_u32 = u32::try_from(price).ok()?;
            (price_u32 >= 1000).then_some((key, price_u32))
        })
        .expect("catalog must contain a genre=0 item with base_price >= 1000");

    feed_s2c(
        &mut session,
        &item_sync(9001, equip_key, ROOM_BAG, 0, 0, 50, 100),
    );
    feed_s2c(
        &mut session,
        &item_sync(9002, equip_key, ROOM_EQUIP, 0, 0, 50, 100),
    );
    session.set_shop_cess_permille(50);
    assert_eq!(session.merchant_shop_view().cess_permille, 50);
    let equip_quote = session
        .shop_sell_quote(9001)
        .expect("bag equipment must yield a sell quote");
    assert!(equip_quote.sellable);
    assert!(equip_quote.net_copper > 0);
    assert!(equip_quote.tax_copper > 0);
    assert_eq!(
        equip_quote,
        estimate_sell_price(equip_base, 0, false, false, false, 50, 100, 50)
    );
    assert_eq!(
        session.shop_sell_quote(9002),
        Some(SellQuote {
            gross_copper: 0,
            tax_copper: 0,
            net_copper: 0,
            is_coin_override: false,
            sellable: false,
        })
    );

    // 5. Non-equipment (genre != 0) skips durability scaling + `/ 2` and multiplies by stack count.
    let (stack_key, stack_base) = (0u16..170)
        .filter_map(|shop_id| session.shop_catalog()?.shop_items(shop_id))
        .flatten()
        .filter_map(|entry| {
            let key = entry.item_key();
            if key.genre == 0 {
                return None;
            }
            let tpl = session.item_catalog()?.get(key)?;
            let price_u32 = u32::try_from(tpl.price()?).ok()?;
            let fits_stack = tpl.stack_cap().is_none_or(|cap| cap >= 3);
            (price_u32 >= 20 && fits_stack).then_some((key, price_u32))
        })
        .max_by_key(|&(_, price)| price)
        .expect("catalog must contain a genre!=0 stackable item with base_price >= 20");

    let stack_count: u16 = 3;
    feed_s2c(
        &mut session,
        &item_sync(9003, stack_key, ROOM_BAG, 1, 0, stack_count, 999),
    );
    let per_unit = estimate_sell_price(stack_base, 0, false, true, false, stack_count, 999, 50);
    let stack_quote = session
        .shop_sell_quote(9003)
        .expect("stackable bag item must yield a sell quote");
    assert!(stack_quote.sellable);
    assert!(stack_quote.net_copper > 0);
    assert!(stack_quote.tax_copper > 0);
    assert_eq!(
        stack_quote,
        SellQuote {
            gross_copper: per_unit.gross_copper.saturating_mul(u32::from(stack_count)),
            tax_copper: per_unit.tax_copper.saturating_mul(u32::from(stack_count)),
            net_copper: per_unit.net_copper.saturating_mul(u32::from(stack_count)),
            is_coin_override: false,
            sellable: true,
        }
    );
}

#[test]
fn npc_say_open_sale_handoff_closes_npc_dialog_locally_and_repair_rejects_undamaged() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "HandoffTester", 50_000);

    // 1. Open NPC Say dialog, select option 0 (emits C2S 0x55/0x01), then receive S2C 0x32/0x00.
    let say_pkt = S2cPlayerShowChat {
        msg_type: 1,
        color: 7,
        flag1: 0,
        flag2: 1,
        reserved: 0,
        msg: "Welcome!|Open Shop|Leave".to_owned(),
        raw_msg_bytes: Box::default(),
    };
    feed_s2c(&mut session, &ServerPacket::PlayerShowChat(say_pkt));
    assert!(session.npc_dialog_view().is_some());

    let reply_pkt = session
        .npc_dialog_confirm_option(0)
        .expect("option 0 must emit C2S 0x55/0x01");
    assert!(matches!(reply_pkt, ClientPacket::Notify(_)));
    let _ = session.drain_outbound_packets();

    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    assert!(session.npc_dialog_view().is_none());
    assert!(session.merchant_shop_view().is_open);

    // Also verify S2C 0x32/0x00 closes an actively open Say dialog locally.
    let say_pkt2 = S2cPlayerShowChat {
        msg_type: 1,
        color: 7,
        flag1: 0,
        flag2: 1,
        reserved: 0,
        msg: "Welcome again!|Open Shop|Leave".to_owned(),
        raw_msg_bytes: Box::default(),
    };
    feed_s2c(&mut session, &ServerPacket::PlayerShowChat(say_pkt2));
    assert!(session.npc_dialog_view().is_some());
    feed_raw_s2c(&mut session, &raw_open_sale_sync(0, 100));
    assert!(session.npc_dialog_view().is_none());
    assert!(session.merchant_shop_view().is_open);

    // 2. can_repair_item + GameSession::shop_repair reject undamaged items before sending C2S 0x26.
    assert!(can_repair_item(50, 100));
    assert!(!can_repair_item(100, 100));
    assert!(!can_repair_item(0, 0));

    let equip_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    feed_s2c(
        &mut session,
        &item_sync(9101, equip_key, ROOM_BAG, 0, 0, 100, 100),
    );
    assert_eq!(
        session.shop_repair(ROOM_BAG, 0, 0, ShopRepairMode::Normal),
        Err(ShopError::ItemNotRepairable)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn sync_world_and_role_switch_purge_queued_equip_shop_exchange_packets() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "EquipShopTester", 50_000);

    let queue_say_and_equip_exchange = |session: &mut GameSession| {
        let say_pkt = S2cPlayerShowChat {
            msg_type: 1,
            color: 7,
            flag1: 0,
            flag2: 1,
            reserved: 0,
            msg: "Token Merchant|Open|Leave".to_owned(),
            raw_msg_bytes: Box::default(),
        };
        feed_s2c(session, &ServerPacket::PlayerShowChat(say_pkt));
        let say_reply = session
            .npc_dialog_confirm_option(0)
            .expect("NPC Say option 0 must queue C2S 0x55/0x01");
        assert!(matches!(
            say_reply,
            ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig {
                sub_opcode: 0x01,
                ..
            }))
        ));

        feed_s2c(
            session,
            &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
                8,
                0,
                "Open([[EquipShop]], 3, [[Shop]]);",
            )),
        );
        let view = session.equip_shop_view();
        assert!(view.is_open);
        assert_eq!(view.shop_id, 3);
        let first_good = view
            .all_goods
            .first()
            .expect("equip shop 3 must have at least one good");
        let first_ex = first_good
            .exchanges
            .first()
            .expect("first good must have at least one exchange mode");
        session
            .equip_shop_exchange(first_good.good_id, first_ex.exchange_id, 1)
            .expect("equip_shop_exchange must queue C2S 0x55/0x03");
    };

    let assert_purged_only_equip_shop = |outbound: &[ClientPacket]| {
        let has_equip_exchange = outbound.iter().any(|pkt| {
            matches!(
                pkt,
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig {
                    sub_opcode: C2sNotifyBig::SUB_EQUIP_SHOP_EXCHANGE,
                    ..
                }))
            )
        });
        assert!(
            !has_equip_exchange,
            "queued C2S 0x55/0x03 packet must be purged: {outbound:?}"
        );
        let has_say_reply = outbound.iter().any(|pkt| {
            matches!(
                pkt,
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig {
                    sub_opcode: 0x01,
                    ..
                }))
            )
        });
        assert!(
            has_say_reply,
            "unrelated C2S 0x55/0x01 Say reply must be preserved: {outbound:?}"
        );
    };

    // 1. SyncWorld (S2C 0x22) closes KUiEquipShop and purges C2S 0x55/0x03 while preserving 0x55/0x01.
    queue_say_and_equip_exchange(&mut session);
    let center = RegionCoord::new(3, 3);
    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: center.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    assert!(!session.equip_shop_view().is_open);
    let after_sync_world = session.drain_outbound_packets();
    assert_purged_only_equip_shop(&after_sync_world);

    // 2. Re-bind player 1001 after SyncWorld, then role switch (PlayerNormalSync with new player_id)
    //    closes KUiEquipShop and purges C2S 0x55/0x03 while preserving C2S 0x55/0x01.
    feed_s2c(
        &mut session,
        &player_normal_packet(1001, "EquipShopTester", 50_000),
    );
    let _ = session.drain_outbound_packets();
    queue_say_and_equip_exchange(&mut session);
    feed_s2c(&mut session, &player_normal_packet(1002, "AltRole", 25_000));
    assert!(!session.equip_shop_view().is_open);
    let after_role_switch = session.drain_outbound_packets();
    assert_purged_only_equip_shop(&after_role_switch);

    // 3. ItemSessionReset (S2C 0x32/0x20) closes KUiEquipShop and purges C2S 0x55/0x03 while preserving 0x55/0x01.
    queue_say_and_equip_exchange(&mut session);
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSessionReset(S2cItemSessionReset { raw_value: 0 }),
    );
    assert!(!session.equip_shop_view().is_open);
    let after_item_reset = session.drain_outbound_packets();
    assert_purged_only_equip_shop(&after_item_reset);
}

#[test]
fn estimate_repair_price_matches_kitem_get_repair_price_formula() {
    use jx2_app::{estimate_item_repair_price, estimate_repair_price, RepairQuote};
    use jx2_item::{ItemInstance, ItemKey, RawItemDetails};

    // Non-repairable: genre != 0, books/armory/coats, cur >= max, max == 0.
    assert_eq!(
        estimate_repair_price(1, 0, 10, 100, 5_000, 0, 0),
        RepairQuote {
            cost_copper: 0,
            repairable: false
        }
    );
    for detail in [0x6bu8, 0x70, 0x72, 0x78] {
        assert_eq!(
            estimate_repair_price(0, detail, 10, 100, 5_000, 0, 0),
            RepairQuote {
                cost_copper: 0,
                repairable: false
            }
        );
    }
    assert_eq!(
        estimate_repair_price(0, 0, 100, 100, 5_000, 0, 0),
        RepairQuote {
            cost_copper: 0,
            repairable: false
        }
    );
    assert_eq!(
        estimate_repair_price(0, 0, 0, 0, 5_000, 0, 0),
        RepairQuote {
            cost_copper: 0,
            repairable: false
        }
    );

    // Costumes (0x6c..=0x6f): (max_dur - cur_dur) * 100_000.
    assert_eq!(
        estimate_repair_price(0, 0x6c, 97, 100, 500, 0, 0),
        RepairQuote {
            cost_copper: 300_000,
            repairable: true
        }
    );

    // Standard equip: ((100 - 40) * 1000) / 100 = 600; + (30 * 600) / 60 = 300 => 900.
    assert_eq!(
        estimate_repair_price(0, 0, 40, 100, 1_000, 30, 0),
        RepairQuote {
            cost_copper: 900,
            repairable: true
        }
    );

    // Floor .max(1) and broken * 2 penalty when cur_dur == 0.
    assert_eq!(
        estimate_repair_price(0, 0, 99, 100, 1, 0, 0),
        RepairQuote {
            cost_copper: 1,
            repairable: true
        }
    );
    assert_eq!(
        estimate_repair_price(0, 0, 0, 100, 1_000, 30, 0),
        RepairQuote {
            cost_copper: 3_000,
            repairable: true
        }
    );

    // Recursive attached_sub_items sum.
    let mut costume_fields = [0u8; 0x51];
    costume_fields[0x1a..0x1c].copy_from_slice(&10u16.to_le_bytes());
    costume_fields[0x1c..0x1e].copy_from_slice(&8u16.to_le_bytes());
    let sub_a = ItemInstance::new(
        1,
        ItemKey {
            genre: 0,
            detail: 0x6c,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: costume_fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("sub_a");
    let sub_b = ItemInstance::new(
        2,
        ItemKey {
            genre: 0,
            detail: 0x6d,
            particular: 2,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: costume_fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("sub_b");
    let parent = ItemInstance::new(
        3,
        ItemKey {
            genre: 0,
            detail: 100,
            particular: 1,
        },
        None,
        None,
        None,
    )
    .expect("parent")
    .with_attached_sub_items(vec![sub_a, sub_b]);
    assert_eq!(
        estimate_item_repair_price(&parent, None),
        RepairQuote {
            cost_copper: 400_000,
            repairable: true
        }
    );

    // Non-composite item with wire bit 0x10000 still includes max_lingqi in repair estimate.
    let mut catalog = jx2_item::ItemCatalog::default();
    catalog.parse_table_bytes(b"Name\tG\tD\tP\tW\tPrice\nWeapon\t0\t0\t1\t1\t1000\n");
    let mut wire_bit_fields = [0u8; 0x51];
    wire_bit_fields[0x15..0x19].copy_from_slice(&0x10001u32.to_le_bytes());
    wire_bit_fields[0x1a..0x1c].copy_from_slice(&100u16.to_le_bytes());
    wire_bit_fields[0x1c..0x1e].copy_from_slice(&40u16.to_le_bytes());
    wire_bit_fields[0x20..0x22].copy_from_slice(&30u16.to_le_bytes());
    let wire_bit_item = ItemInstance::new(
        4,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: wire_bit_fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("wire_bit_item");
    assert_eq!(
        estimate_item_repair_price(&wire_bit_item, Some(&catalog)),
        RepairQuote {
            cost_copper: 900,
            repairable: true,
        }
    );
}

#[test]
fn ib_shop_s2c_balance_catalog_sync_and_per_unit_checkout() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 701, "IbBuyer", 0);

    // S2C 0x34 0x59/0x5a sets authoritative ib_gold_coin = 300.
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 701,
            pairs: vec![(0x59, 300), (0x5a, 0)],
        }),
    );
    assert_eq!(session.local_ib_gold_coin(), 300);
    assert_eq!(session.local_collection_coin(), 0);

    // Opening queues C2S 0x26/0x23 once (deduplicated on second call).
    session.open_ib_shop(1);
    session.open_ib_shop(1);
    let sent = session.drain_outbound_packets();
    assert_eq!(
        sent,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::ib_shop_request_sorts()
        ))]
    );

    // S2C 0x74 + S2C 0x32/0x24 update state and emit ParityS2cEvent.
    feed_s2c(
        &mut session,
        &ServerPacket::IbShopSortListSync(S2cIbShopSortListSync {
            sorts: vec![
                S2cIbShopSortEntry {
                    page_count: 1,
                    name: "Hot".into(),
                    desc: "Featured".into(),
                },
                S2cIbShopSortEntry {
                    page_count: 3,
                    name: "Gear".into(),
                    desc: "Equipment".into(),
                },
            ],
        }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::OpenIbShopSync(S2cOpenIbShopSync::new(1)),
    );
    let events = session.drain_parity_s2c_events();
    assert!(events
        .iter()
        .any(|e| matches!(e, ParityS2cEvent::IbShopSortListSync(p) if p.sorts.len() == 2)));
    assert!(events
        .iter()
        .any(|e| matches!(e, ParityS2cEvent::OpenIbShop(p) if p.raw_value == 1)));

    // Page request queues C2S 0x26/0x21 once (deduplicated on second call).
    session.request_ib_shop_page(1, 1);
    session.request_ib_shop_page(1, 1);
    let sent = session.drain_outbound_packets();
    assert_eq!(
        sent,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::ib_shop_request_page(1, 1)
        ))]
    );

    // S2C 0x71 populates page (1, 1) with an item costing 120 Gold Coin (want_type = 10).
    feed_s2c(
        &mut session,
        &ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            sort: 1,
            page: 1,
            entries: vec![S2cIbShopPageEntry {
                label_type: 0,
                flag_b: 0,
                name: "SyncScroll".into(),
                desc: "Server item".into(),
                wants: vec![IbShopWireComponent::Currency {
                    kind: 10,
                    count: 120,
                }],
                gives: vec![IbShopWireComponent::Item {
                    genre: 2,
                    detail: 1,
                    particular: 50001,
                    count: 1,
                    param: 0,
                    time_limit: 0,
                    exp_mul: 0,
                    jinjuan_mul: 0,
                }],
            }],
        }),
    );

    let view = session.ib_shop_view();
    assert!(view.is_open);
    assert_eq!(view.sorts.len(), 2);
    assert_eq!(view.available_pages, vec![1, 2]);
    assert_eq!(view.page_items.len(), 1);
    assert_eq!(view.page_items[0].name, "SyncScroll");
    assert_eq!(view.page_items[0].want_count, 120);

    // Buying 2 emits 2 individual C2S 0x55/0x00 packets with param2 = 120.
    let pkts = session
        .ib_shop_checkout(1, 1, 0, 2, 1_700_000_000)
        .expect("2 * 120 <= 300");
    let expected = vec![
        C2sNotifyBig::ib_shop_buy(1, 1, 0, 120),
        C2sNotifyBig::ib_shop_buy(1, 1, 0, 120),
    ];
    assert_eq!(pkts, expected);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![
            ClientPacket::Notify(C2sNotifyEnvelope::Big(expected[0])),
            ClientPacket::Notify(C2sNotifyEnvelope::Big(expected[1])),
        ]
    );

    // Buying 3 (360 > 300) is rejected with 0 packets queued.
    assert_eq!(
        session.ib_shop_checkout(1, 1, 0, 3, 1_700_000_000),
        Err(CoinShopError::InsufficientCoins)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn ib_shop_sort_list_filters_empty_sorts_and_trims_phantom_page_zero() {
    let mut session = new_configured_session();
    session.open_ib_shop(1);
    assert!(!session.ib_shop_view().page_items.is_empty());

    feed_s2c(
        &mut session,
        &ServerPacket::IbShopSortListSync(S2cIbShopSortListSync {
            sorts: (0..13)
                .map(|sort| S2cIbShopSortEntry {
                    page_count: match sort {
                        0 | 9 | 10 | 11 => 0,
                        1 => 4,
                        _ => 2,
                    },
                    name: format!("Sort {sort}"),
                    desc: String::new(),
                })
                .collect(),
        }),
    );

    let view = session.ib_shop_view();
    let sort_ids: Vec<_> = view.sorts.iter().map(|sort| sort.sort_id).collect();
    assert_eq!(sort_ids, vec![1, 2, 3, 4, 5, 6, 7, 8, 12]);
    assert_eq!(view.available_pages, vec![1, 2, 3]);
    assert!(view.page_items.is_empty());
    for sort in [0, 9, 10, 11] {
        session.open_ib_shop(sort);
        assert!(session.ib_shop_view().available_pages.is_empty());
    }
}

#[test]
fn ib_shop_page_sync_preserves_wire_grid_coords() {
    let mut session = new_configured_session();
    session.open_ib_shop(1);
    feed_s2c(
        &mut session,
        &ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            sort: 1,
            page: 1,
            entries: vec![S2cIbShopPageEntry {
                label_type: 2,
                flag_b: 4,
                name: "Grid item".into(),
                desc: String::new(),
                wants: Vec::new(),
                gives: Vec::new(),
            }],
        }),
    );

    let view = session.ib_shop_view();
    let [item] = view.page_items.as_slice() else {
        panic!("expected a single synced item");
    };
    assert_eq!((item.x, item.y), (2, 4));
}

#[test]
fn ib_shop_reopen_clears_stuck_requested_pages() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 704, "IbRetry", 0);
    session.open_ib_shop(1);
    session.drain_outbound_packets();

    let page_request = C2sNotify::ib_shop_request_page(1, 1);
    let expected = vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
        page_request,
    ))];
    session.request_ib_shop_page(1, 1);
    session.request_ib_shop_page(1, 1);
    assert_eq!(session.drain_outbound_packets(), expected);

    let mut reopened = session.ib_shop_state().clone();
    reopened.open(1);
    assert_eq!(reopened.request_page_if_needed(1, 1), Some(page_request));

    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    assert!(!session.ib_shop_view().is_open);
    let mut closed = session.ib_shop_state().clone();
    assert_eq!(closed.request_page_if_needed(1, 1), Some(page_request));

    session.open_ib_shop(1);
    session.request_ib_shop_page(1, 1);
    assert_eq!(session.drain_outbound_packets(), expected);
}

#[test]
fn ib_shop_catalog_accessor_returns_configured_catalog() {
    let session = new_configured_session();
    assert!(session.ib_shop_catalog().is_some());
}

#[test]
fn ib_shop_silver_sort_uses_page_zero() {
    let mut session = new_configured_session();
    session.open_ib_shop(0);
    feed_s2c(
        &mut session,
        &ServerPacket::IbShopSortListSync(S2cIbShopSortListSync {
            sorts: vec![S2cIbShopSortEntry {
                page_count: 1,
                name: "Silver".into(),
                desc: String::new(),
            }],
        }),
    );

    let mut state = session.ib_shop_state().clone();
    state.set_page(0);
    assert_eq!(state.active_page(), 0);
    let view = state.project_view(session.ib_shop_catalog(), session.inventory());
    assert_eq!(view.available_pages, vec![0]);
    assert_eq!(view.active_page, 0);
}

#[test]
fn ib_shop_checkout_rejects_expired_day_limit_within_1800s_buffer() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 702, "IbExpiry", 0);

    let ib_tsv = b"Sort\tPage\tX\tY\tDescription\tInformation\tGiveItem1Type\tGiveItem1Genre\tGiveItem1Detail\tGiveItem1Particular\tGiveItem1Count\tWantItem1Type\tWantItem1Genre\tWantItem1Detail\tWantItem1Particular\tWantItem1Count\tTimeLimit\tDayLimit\r\n\
                   1\t1\t1\t1\tCutoffItem\t50 Coin\t6\t2\t1\t50002\t1\t10\t\t\t\t50\t0\t2026,12,31\r\n";
    let catalog = IbShopCatalog::from_bytes(ib_tsv, None, None, None).expect("ib cat");
    session.configure_ib_shop_catalog(catalog);

    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 702,
            pairs: vec![(0x59, 100), (0x5a, 0)],
        }),
    );

    // 2026-12-31 00:00:00 UTC.
    let dl: i64 = 1_798_675_200;
    assert_eq!(
        session.ib_shop_checkout(1, 1, 0, 1, dl - 1800),
        Err(CoinShopError::Expired)
    );
    assert!(session.drain_outbound_packets().is_empty());

    let pkts = session
        .ib_shop_checkout(1, 1, 0, 1, dl - 1801)
        .expect("dl - 1801 passes > now + 1800 gate");
    assert_eq!(pkts, vec![C2sNotifyBig::ib_shop_buy(1, 1, 0, 50)]);
}

#[test]
fn ib_shop_checkout_validates_want_types_6_7_8_9() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 703, "IbCurrency", 100);

    let ib_tsv = b"Sort\tPage\tX\tY\tDescription\tInformation\tGiveItem1Type\tGiveItem1Genre\tGiveItem1Detail\tGiveItem1Particular\tGiveItem1Count\tWantItem1Type\tWantItem1Genre\tWantItem1Detail\tWantItem1Particular\tWantItem1Count\tTimeLimit\tDayLimit\r\n\
                   1\t1\t1\t1\tMatItem\tCost 5 Mat\t6\t2\t1\t50010\t1\t6\t2\t1\t198\t5\t0\t0\r\n\
                   1\t1\t2\t1\tSilverItem\tCost 150 Silver\t6\t2\t1\t50011\t1\t7\t\t\t\t150\t0\t0\r\n\
                   1\t1\t3\t1\tLittleYP\tCost 1 LYP\t6\t2\t1\t50012\t1\t8\t\t\t\t1\t0\t0\r\n\
                   1\t1\t4\t1\tBigYP\tCost 1 BYP\t6\t2\t1\t50013\t1\t9\t\t\t\t1\t0\t0\r\n";
    let catalog = IbShopCatalog::from_bytes(ib_tsv, None, None, None).expect("ib cat");
    session.configure_ib_shop_catalog(catalog);

    // WantItemType 6 checks InventoryState GDP balance.
    assert_eq!(
        session.ib_shop_checkout(1, 1, 0, 1, 0),
        Err(CoinShopError::InsufficientCoins)
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            8801,
            2,
            1,
            198,
            5,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
    );
    let pkts = session
        .ib_shop_checkout(1, 1, 0, 1, 0)
        .expect("5 bag coins cover cost 5");
    assert_eq!(pkts, vec![C2sNotifyBig::ib_shop_buy(1, 1, 0, 5)]);
    let _ = session.drain_outbound_packets();

    // WantItemType 7 checks bag_silver.
    assert_eq!(
        session.ib_shop_checkout(1, 1, 1, 1, 0),
        Err(CoinShopError::InsufficientSilver)
    );
    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync {
            new_bag_silver: 200,
        }),
    );
    let pkts = session
        .ib_shop_checkout(1, 1, 1, 1, 0)
        .expect("200 bag silver covers cost 150");
    assert_eq!(pkts, vec![C2sNotifyBig::ib_shop_buy(1, 1, 1, 150)]);
    let _ = session.drain_outbound_packets();

    // WantItemType 8 and 9 return InsufficientYinpiao while Yinpiao balance is 0 (U-IB-1).
    assert_eq!(
        session.ib_shop_checkout(1, 1, 2, 1, 0),
        Err(CoinShopError::InsufficientYinpiao)
    );
    assert_eq!(
        session.ib_shop_checkout(1, 1, 3, 1, 0),
        Err(CoinShopError::InsufficientYinpiao)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn vip_card_tasks_0xca4_0xca5_and_0xd28_evaluate_active_card_and_activity_condition() {
    let mut session = new_configured_session();
    let catalog = IbShopCatalog::from_vfs(&item_vfs()).expect("load real vip_card.txt");
    session.configure_ib_shop_catalog(catalog);

    let act: i32 = 1_700_000_000;
    let act_i64 = i64::from(act);
    assert!(!session.has_active_vip_card(act_i64));
    assert!(!session.check_vip_card_condition(act_i64));

    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: u32::from(VIP_CARD_ID_TASK_ID),
            value: 1,
        }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: u32::from(VIP_CARD_ACTIVATE_TIME_TASK_ID),
            value: act,
        }),
    );

    assert_eq!(
        session.active_vip_card(act_i64 + 100).map(|c| c.id),
        Some(1)
    );
    assert!(session.check_vip_card_condition(act_i64 + 30 * 86_400 - 1));
    assert!(!session.check_vip_card_condition(act_i64 + 30 * 86_400));

    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: u32::from(VIP_CARD_MONTHLY_YM_TASK_ID),
            value: 202612,
        }),
    );
    // 2026-12-31 00:00:00 UTC vs 2027-01-01 00:00:00 UTC.
    assert!(!session.has_active_vip_card(1_798_675_200));
    assert!(session.check_vip_card_condition(1_798_675_200));
    assert!(!session.check_vip_card_condition(1_798_761_600));

    // IBShop VIP level/exp tasks remain untouched.
    assert_eq!(session.quest_store().task_value(0x0c3f), 0);
    assert_eq!(session.quest_store().task_value(0x0c40), 0);
}
