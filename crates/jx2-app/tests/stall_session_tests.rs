use std::path::Path;
use std::sync::Arc;

use jx2_app::{
    BuyerStallStage, GameSession, SellerStallStage, StallError, STALL_REMOTE_CLOSED_NOTICE,
};
use jx2_item::{
    default_profile_rooms, EquipRequirements, EquipmentSlot, InventoryLocation, ItemKey,
    EQUIP_SLOT_COUNT, ROOM_BAG, ROOM_STALL_BUY, ROOM_STALL_SELL, ROOM_SWAP_SCRATCH,
};
use jx2_protocol::npc::{NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sStallBuy, C2sStallSetSellAdv, C2sStallSetSellState, C2sStallViewStall, C2sTradeCmd,
    C2sTradeReplyStart, ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cBagSilverSync,
    S2cItemMoved, S2cItemRemove, S2cItemSessionReset, S2cItemSync, S2cNpcMinSync, S2cNpcPosMinSync,
    S2cOpenUiSync, S2cStallAdvSync, S2cStallRestoreSync, S2cSyncWorld, S2cTradeApplySync,
    ServerPacket, StallItemPrice,
};
use jx2_render::RegionCoord;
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

fn feed_player_normal_sync(session: &mut GameSession, player_id: u32, name: &str, bag_silver: i32) {
    feed_s2c(
        session,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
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
        })),
    );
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
    feed_player_normal_sync(session, player_id, name, bag_silver);
    let _ = session.drain_outbound_packets();
}

fn spawn_aoi_player(session: &mut GameSession, dw_id: u32, name: &str) {
    feed_s2c(
        session,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: dw_id,
            position: PackedNpcPosition {
                mps_x: 3 * 512 + 160,
                mps_y: 3 * 1024 + 160,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 5,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 1,
            command_params: [0; 5],
            aux_flags_57_5d: [0; 7],
            linked_npc_ids: [0; 5],
            master_id: 0,
            tong_banner_raw: 0,
            tong_name_id: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            mount_aura_byte_c3: 0,
            mount_aura_flag_c4: 0,
            mount_aura_word_c5: 0,
            aux_c7: 0,
            secondary_name: String::new(),
            stall_name: String::new(),
            title: String::new(),
            name: name.to_string(),
        })),
    );
}

fn item_sync(item_id: u32, room: u8, x: u8, y: u8, price: u32) -> ServerPacket {
    let key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let mut pkt = S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        0,
        ItemGridCoord::new(room, x, y),
    );
    pkt.price = price;
    ServerPacket::ItemSync(Box::new(pkt))
}

fn min_sync_stall(dw_id: u32, stall_state: u8) -> ServerPacket {
    let flag2 = (stall_state & 1) << 1;
    ServerPacket::NpcMinSync(S2cNpcMinSync {
        id: dw_id,
        life_percent: 100,
        dir: 0,
        flags: NpcMinFlags {
            bit14: false,
            bit15: true,
            value3: 1,
            flag2,
            camp_raw: stall_state,
            bit28: false,
            bit29: false,
            bit30: false,
        },
    })
}

#[test]
fn seller_restore_batching_open_guards_sale_and_auto_close() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Alice", 50_000);
    spawn_aoi_player(&mut session, 2002, "Bob");

    // 1. S2C 0x5b login restore before Room 7 items arrive, plus an empty-Room-7 open check.
    feed_s2c(
        &mut session,
        &ServerPacket::StallRestoreSync(
            S2cStallRestoreSync::new("Tiệm Thuốc", vec![StallItemPrice::new(8001, 25_000)])
                .unwrap(),
        ),
    );
    assert_eq!(session.seller_stall_view().banner, "Tiệm Thuốc");
    assert_eq!(
        session.sim.world.entity_stall_banner(1001),
        Some("Tiệm Thuốc")
    );
    assert_eq!(session.stall_open(), Err(StallError::EmptyStallRoom));

    // Populate 10 items into Room 7 (item 8001 picks up restored price 25_000; 8002..=8010 unpriced).
    for idx in 0..10u32 {
        let x = (idx % 5) as u8;
        let y = (idx / 5) as u8;
        feed_s2c(
            &mut session,
            &item_sync(8001 + idx, ROOM_STALL_SELL, x, y, 0),
        );
    }
    let view = session.seller_stall_view();
    assert_eq!(view.items.len(), 10);
    assert_eq!(view.items[0].price_copper, 25_000);
    assert!(!view.all_items_priced);
    assert_eq!(
        session
            .inventory()
            .unwrap()
            .item(8001)
            .unwrap()
            .item
            .stall_price,
        25_000
    );

    // 2. Reject open if unpriced items exist.
    assert_eq!(session.stall_open(), Err(StallError::UnpricedItems));

    // 3. Mark prices on all 10 Room 7 items -> emits two C2S 0x42 frames (7 + 3 items).
    let entries: Vec<(u32, u32)> = (0..10u32)
        .map(|idx| (8001 + idx, (idx + 1) * 1_000))
        .collect();
    let batches = session
        .stall_mark_prices(&entries)
        .expect("marking 10 Room 7 items should succeed");
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].items.len(), 7);
    assert_eq!(batches[1].items.len(), 3);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![
            ClientPacket::StallMarkPrice(batches[0].clone()),
            ClientPacket::StallMarkPrice(batches[1].clone()),
        ]
    );
    assert!(session.seller_stall_view().all_items_priced);

    // Verify invalid price / non-Room-7 item rejections.
    feed_s2c(&mut session, &item_sync(9001, ROOM_BAG, 0, 0, 0));
    assert_eq!(
        session.stall_mark_prices(&[(9001, 500)]),
        Err(StallError::ItemNotInStall)
    );
    assert_eq!(
        session.stall_mark_prices(&[(8001, 0)]),
        Err(StallError::InvalidPrice)
    );

    // 4. Clearing banner causes stall_open to reject EmptyBanner; setting a new banner emits C2S 0x41.
    let clear_pkt = session.stall_set_banner("").expect("clear banner");
    assert_eq!(clear_pkt, C2sStallSetSellAdv::new(""));
    assert_eq!(session.stall_open(), Err(StallError::EmptyBanner));
    let _ = session.drain_outbound_packets();

    session.stall_open_manage();
    assert_eq!(session.seller_stall_view().banner, "Cửa hiệu Alice");
    assert_eq!(
        session.seller_stall_view().stage,
        SellerStallStage::Preparing
    );

    let set_pkt = session
        .stall_set_banner("Hàng Hiếm JX2")
        .expect("set banner");
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::StallSetSellAdv(set_pkt)]
    );

    // 5. Open stall -> C2S 0x43(1) -> S2C 0x59 updates WorldEntity.secondary_name -> S2C 0x6d(1) locks Room 7.
    let open_pkt = session.stall_open().expect("stall_open should pass");
    assert_eq!(open_pkt, C2sStallSetSellState::new(1));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::StallSetSellState(open_pkt)]
    );
    assert_eq!(
        session.seller_stall_view().stage,
        SellerStallStage::Preparing
    );

    feed_s2c(
        &mut session,
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(1001, "Hàng Hiếm JX2")),
    );
    assert_eq!(
        session.sim.world.entity_stall_banner(1001),
        Some("Hàng Hiếm JX2")
    );

    feed_s2c(&mut session, &min_sync_stall(1001, 1));
    assert_eq!(session.sim.world.entity_stall_state(1001), Some(1));
    assert_eq!(
        session.seller_stall_view().stage,
        SellerStallStage::Stalling
    );

    // Room 2 <-> Room 7 moves and price edits are locked while Stalling.
    assert!(!session.request_item_move(
        9001,
        InventoryLocation {
            room: ROOM_STALL_SELL,
            x: 0,
            y: 2,
        },
        EquipRequirements::Met,
    ));
    assert!(!session.request_item_move(
        8001,
        InventoryLocation {
            room: ROOM_BAG,
            x: 1,
            y: 0,
        },
        EquipRequirements::Met,
    ));
    assert_eq!(
        session.stall_mark_prices(&[(8001, 9_999)]),
        Err(StallError::StallOpen)
    );
    assert_eq!(
        session.stall_set_banner("Locked"),
        Err(StallError::StallOpen)
    );

    // Incoming trade invite while stalling is auto-declined.
    feed_s2c(
        &mut session,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(2002)),
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Trade(C2sTradeCmd::ReplyStart(
            C2sTradeReplyStart::new(false, 2002),
        ))]
    );

    // 6. Item sale (S2C 0x32/0x01 + S2C 0x32/0x02 net silver) prunes Room 7 item & price.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 8001 }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync::new(50_950)),
    );
    assert_eq!(session.silver_ledger().bag_silver(), 50_950);
    assert_eq!(session.seller_stall_view().items.len(), 9);
    assert!(!session
        .seller_stall_view()
        .marked_prices
        .contains_key(&8001));

    // 7. S2C 0x6d(stall_state=0) auto-closes stall and unlocks Room 7 moves.
    feed_s2c(&mut session, &min_sync_stall(1001, 0));
    assert_eq!(session.seller_stall_view().stage, SellerStallStage::Closed);
    assert!(session.request_item_move(
        8002,
        InventoryLocation {
            room: ROOM_BAG,
            x: 1,
            y: 0,
        },
        EquipRequirements::Met,
    ));
    let _ = session.drain_outbound_packets();

    // Server confirms move out of Room 7 -> prunes marked_prices and resets item.stall_price.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoved(S2cItemMoved::new(8002, ItemGridCoord::new(ROOM_BAG, 1, 0))),
    );
    assert!(!session
        .seller_stall_view()
        .marked_prices
        .contains_key(&8002));
    assert_eq!(
        session
            .inventory()
            .unwrap()
            .item(8002)
            .unwrap()
            .item
            .stall_price,
        0
    );

    // Verify manual stall_close flow.
    feed_s2c(&mut session, &min_sync_stall(1001, 1));
    assert_eq!(
        session.seller_stall_view().stage,
        SellerStallStage::Stalling
    );
    let close_pkt = session.stall_close().expect("stall_close");
    assert_eq!(close_pkt, C2sStallSetSellState::new(0));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::StallSetSellState(close_pkt)]
    );
    feed_s2c(&mut session, &min_sync_stall(1001, 0));
    assert_eq!(session.stall_close(), Err(StallError::StallNotOpen));
}

#[test]
fn buyer_browse_buy_stale_price_resync_and_remote_close() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Buyer", 10_000);
    spawn_aoi_player(&mut session, 2002, "SellerBob");

    // 1. Inspect fails if target seller is not stalling or invalid.
    assert_eq!(session.stall_inspect(1001), Err(StallError::InvalidSeller));
    assert_eq!(
        session.stall_inspect(2002),
        Err(StallError::SellerNotStalling)
    );

    // Seller opens stall with banner via S2C 0x59 + S2C 0x6d(1).
    feed_s2c(
        &mut session,
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(2002, "Shop Bob")),
    );
    feed_s2c(&mut session, &min_sync_stall(2002, 1));
    assert_eq!(session.sim.world.entity_stall_state(2002), Some(1));
    assert_eq!(
        session.sim.world.entity_stall_banner(2002),
        Some("Shop Bob")
    );

    // 2. stall_inspect emits C2S 0x44 -> Fetching.
    let inspect_pkt = session.stall_inspect(2002).expect("stall_inspect");
    assert_eq!(inspect_pkt, C2sStallViewStall::new(2002));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::StallViewStall(inspect_pkt)]
    );
    assert_eq!(
        session.buyer_stall_view().stage,
        BuyerStallStage::Fetching { seller_dw_id: 2002 }
    );

    // 3. Server streams Room 9 items + S2C 0x32/0x07(0x0e, 1) -> Browsing.
    feed_s2c(&mut session, &item_sync(7001, ROOM_STALL_BUY, 0, 0, 4_000));
    feed_s2c(&mut session, &item_sync(7002, ROOM_STALL_BUY, 1, 0, 25_000));
    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
    );
    let view = session.buyer_stall_view();
    assert_eq!(
        view.stage,
        BuyerStallStage::Browsing {
            seller_dw_id: 2002,
            seller_banner: "Shop Bob".to_string(),
        }
    );
    assert_eq!(view.items.len(), 2);
    assert_eq!(view.items[0].price_copper, 4_000);
    assert_eq!(view.items[1].price_copper, 25_000);

    // Room 9 items cannot be moved locally via request_item_move.
    assert!(!session.request_item_move(
        7001,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0,
        },
        EquipRequirements::Met,
    ));

    // Insufficient silver rejects before queueing C2S 0x45.
    assert_eq!(session.stall_buy(7002), Err(StallError::InsufficientSilver));

    // 4. stall_buy emits C2S 0x45 with exact expected_price without mutating Bag or Silver locally.
    let buy_pkt = session.stall_buy(7001).expect("stall_buy");
    assert_eq!(buy_pkt, C2sStallBuy::new(2002, 7001, 4_000));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::StallBuy(buy_pkt)]
    );
    assert_eq!(
        session.buyer_stall_view().stage,
        BuyerStallStage::Buying {
            seller_dw_id: 2002,
            seller_banner: "Shop Bob".to_string(),
            pending_item_id: 7001,
        }
    );
    assert_eq!(session.silver_ledger().bag_silver(), 10_000);
    assert_eq!(
        session
            .inventory()
            .unwrap()
            .room_view(ROOM_BAG)
            .unwrap()
            .cells
            .iter()
            .flatten()
            .count(),
        0
    );

    // 5. Stale-price re-sync: S2C 0x31(room=9, new_price) + S2C 0x32/0x07 refreshes Room 9 cleanly.
    feed_s2c(&mut session, &item_sync(7001, ROOM_STALL_BUY, 0, 0, 6_500));
    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
    );
    let refreshed = session.buyer_stall_view();
    assert_eq!(
        refreshed.stage,
        BuyerStallStage::Browsing {
            seller_dw_id: 2002,
            seller_banner: "Shop Bob".to_string(),
        }
    );
    // Removed item 7002 is gone from the fresh snapshot, and 7001 carries the updated price.
    assert_eq!(refreshed.items.len(), 1);
    assert_eq!(refreshed.items[0].item.id, 7001);
    assert_eq!(refreshed.items[0].price_copper, 6_500);
    assert_eq!(session.silver_ledger().bag_silver(), 10_000);

    // 6. Successful buy at refreshed price receives S2C 0x31(room=2) + S2C 0x32/0x02.
    let buy2 = session.stall_buy(7001).expect("buy at refreshed price");
    assert_eq!(buy2, C2sStallBuy::new(2002, 7001, 6_500));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::StallBuy(buy2)]
    );
    feed_s2c(&mut session, &item_sync(7001, ROOM_BAG, 0, 0, 0));
    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync::new(3_500)),
    );
    assert_eq!(session.silver_ledger().bag_silver(), 3_500);
    assert_eq!(
        session
            .inventory()
            .unwrap()
            .item(7001)
            .unwrap()
            .location
            .room,
        ROOM_BAG
    );
    assert_eq!(
        session.buyer_stall_view().stage,
        BuyerStallStage::Browsing {
            seller_dw_id: 2002,
            seller_banner: "Shop Bob".to_string(),
        }
    );

    // 7. Remote seller S2C 0x6d(stall_state=0) clears Room 9, closes buyer view, and sets notice.
    feed_s2c(&mut session, &item_sync(7003, ROOM_STALL_BUY, 0, 0, 1_000));
    feed_s2c(&mut session, &min_sync_stall(2002, 0));
    let closed_view = session.buyer_stall_view();
    assert_eq!(closed_view.stage, BuyerStallStage::Idle);
    assert!(closed_view.items.is_empty());
    assert_eq!(
        closed_view.last_notice.as_deref(),
        Some(STALL_REMOTE_CLOSED_NOTICE)
    );

    // Also verify S2C 0x25(hint=1, val8=0) triggers remote buyer close identically.
    feed_s2c(
        &mut session,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: 2002,
            position: PackedNpcPosition {
                mps_x: 3 * 512 + 160,
                mps_y: 3 * 1024 + 160,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 0x1100, // hint=1, val8=1
            flags2: 0,
        }),
    );
    session.stall_inspect(2002).unwrap();
    let _ = session.drain_outbound_packets();
    feed_s2c(&mut session, &item_sync(7004, ROOM_STALL_BUY, 0, 0, 500));
    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: 2002,
            position: PackedNpcPosition {
                mps_x: 3 * 512 + 160,
                mps_y: 3 * 1024 + 160,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 0x1000, // hint=1, val8=0
            flags2: 0,
        }),
    );
    assert_eq!(session.buyer_stall_view().stage, BuyerStallStage::Idle);
    assert!(session.buyer_stall_view().items.is_empty());
    assert_eq!(
        session.buyer_stall_view().last_notice.as_deref(),
        Some(STALL_REMOTE_CLOSED_NOTICE)
    );
}

#[test]
fn sync_world_preserves_seller_room7_and_resets_on_role_switch_or_item_reset() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Alice", 50_000);
    spawn_aoi_player(&mut session, 2002, "SellerBob");

    feed_s2c(&mut session, &item_sync(5001, ROOM_BAG, 0, 0, 0));
    feed_s2c(&mut session, &item_sync(8001, ROOM_STALL_SELL, 0, 0, 0));
    session.stall_set_banner("Alice Stall").unwrap();
    session.stall_mark_prices(&[(8001, 2_500)]).unwrap();
    feed_s2c(&mut session, &min_sync_stall(1001, 1));
    assert_eq!(
        session.seller_stall_view().stage,
        SellerStallStage::Stalling
    );

    feed_s2c(&mut session, &min_sync_stall(2002, 1));
    session.stall_inspect(2002).unwrap();
    feed_s2c(&mut session, &item_sync(7001, ROOM_STALL_BUY, 0, 0, 1_200));
    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
    );
    assert!(matches!(
        session.buyer_stall_view().stage,
        BuyerStallStage::Browsing { .. }
    ));

    // Same-character SyncWorld clears Room 9 / buyer stall and closes seller Stalling stage,
    // while preserving persistent Room 7 items, banner, and marked_prices.
    feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: RegionCoord::new(4, 4).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );

    let after_sync_world = session.seller_stall_view();
    assert_eq!(after_sync_world.stage, SellerStallStage::Closed);
    assert_eq!(after_sync_world.banner, "Alice Stall");
    assert_eq!(after_sync_world.marked_prices.get(&8001), Some(&2_500));
    assert_eq!(after_sync_world.items.len(), 1);
    assert_eq!(after_sync_world.items[0].price_copper, 2_500);

    let buyer = session.buyer_stall_view();
    assert_eq!(buyer.stage, BuyerStallStage::Idle);
    assert!(buyer.items.is_empty());
    assert_eq!(buyer.last_notice, None);

    assert!(session.inventory().unwrap().item(5001).is_some());
    assert!(session.inventory().unwrap().item(8001).is_some());
    assert!(session.inventory().unwrap().item(7001).is_none());
    assert!(session.drain_outbound_packets().is_empty());

    // Same-character PlayerNormalSync after SyncWorld preserves Room 7, banner, and prices.
    feed_player_normal_sync(&mut session, 1001, "Alice", 50_000);
    let after_same_role = session.seller_stall_view();
    assert_eq!(after_same_role.stage, SellerStallStage::Closed);
    assert_eq!(after_same_role.banner, "Alice Stall");
    assert_eq!(after_same_role.marked_prices.get(&8001), Some(&2_500));
    assert_eq!(after_same_role.items.len(), 1);
    assert_eq!(
        session
            .inventory()
            .unwrap()
            .item(8001)
            .unwrap()
            .item
            .stall_price,
        2_500
    );

    // Role switch (SyncWorld -> different-character PlayerNormalSync) wipes Room 7, banner, and prices.
    bind_local_player(&mut session, 2002, "Bob", 10_000);
    let after_role_switch = session.seller_stall_view();
    assert_eq!(after_role_switch.stage, SellerStallStage::Closed);
    assert!(after_role_switch.banner.is_empty());
    assert!(after_role_switch.marked_prices.is_empty());
    assert!(after_role_switch.items.is_empty());
    assert!(session.inventory().unwrap().item(8001).is_none());

    // Direct role switch (PlayerNormalSync without SyncWorld) also wipes Room 7, banner, and prices.
    feed_s2c(&mut session, &item_sync(8003, ROOM_STALL_SELL, 0, 0, 0));
    session.stall_set_banner("Bob Direct").unwrap();
    session.stall_mark_prices(&[(8003, 4_400)]).unwrap();
    feed_player_normal_sync(&mut session, 3003, "Charlie", 15_000);
    let after_direct_switch = session.seller_stall_view();
    assert_eq!(after_direct_switch.stage, SellerStallStage::Closed);
    assert!(after_direct_switch.banner.is_empty());
    assert!(after_direct_switch.marked_prices.is_empty());
    assert!(after_direct_switch.items.is_empty());
    assert!(session.inventory().unwrap().item(8003).is_none());

    // ItemSessionReset (0x32/0x20) also wipes Room 7, banner, marked_prices, and buyer stall.
    feed_s2c(&mut session, &item_sync(8002, ROOM_STALL_SELL, 0, 0, 0));
    session.stall_set_banner("Bob Stall").unwrap();
    session.stall_mark_prices(&[(8002, 3_300)]).unwrap();
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSessionReset(S2cItemSessionReset { raw_value: 0 }),
    );
    let after_item_reset = session.seller_stall_view();
    assert_eq!(after_item_reset.stage, SellerStallStage::Closed);
    assert!(after_item_reset.banner.is_empty());
    assert!(after_item_reset.marked_prices.is_empty());
    assert!(after_item_reset.items.is_empty());
    assert!(session.inventory().unwrap().item(8002).is_none());
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn buyer_silent_rejection_allows_immediate_retry_on_another_item() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Buyer", 20_000);
    spawn_aoi_player(&mut session, 2002, "SellerBob");

    feed_s2c(
        &mut session,
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(2002, "Shop Bob")),
    );
    feed_s2c(&mut session, &min_sync_stall(2002, 1));
    session.stall_inspect(2002).unwrap();
    let _ = session.drain_outbound_packets();

    feed_s2c(&mut session, &item_sync(7001, ROOM_STALL_BUY, 0, 0, 3_000));
    feed_s2c(&mut session, &item_sync(7002, ROOM_STALL_BUY, 1, 0, 5_000));
    feed_s2c(
        &mut session,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
    );

    // First buy enters Buying; server rejects silently (no S2C 0x31/0x32 re-sync).
    let first_buy = session.stall_buy(7001).expect("first buy");
    assert_eq!(first_buy, C2sStallBuy::new(2002, 7001, 3_000));
    assert_eq!(
        session.buyer_stall_view().stage,
        BuyerStallStage::Buying {
            seller_dw_id: 2002,
            seller_banner: "Shop Bob".to_string(),
            pending_item_id: 7001,
        }
    );

    // Buying another item immediately while still in Buying must succeed and update pending_item_id.
    let second_buy = session
        .stall_buy(7002)
        .expect("buy after silent rejection must not soft-lock");
    assert_eq!(second_buy, C2sStallBuy::new(2002, 7002, 5_000));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![
            ClientPacket::StallBuy(first_buy),
            ClientPacket::StallBuy(second_buy),
        ]
    );
    assert_eq!(
        session.buyer_stall_view().stage,
        BuyerStallStage::Buying {
            seller_dw_id: 2002,
            seller_banner: "Shop Bob".to_string(),
            pending_item_id: 7002,
        }
    );

    // Successful commit returns stage to Browsing.
    feed_s2c(&mut session, &item_sync(7002, ROOM_BAG, 0, 0, 0));
    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync::new(15_000)),
    );
    assert_eq!(
        session.buyer_stall_view().stage,
        BuyerStallStage::Browsing {
            seller_dw_id: 2002,
            seller_banner: "Shop Bob".to_string(),
        }
    );
}

#[test]
fn swap_displacing_room7_item_clears_stall_price_in_scratch_and_bag() {
    let mut session = new_configured_session();
    bind_local_player(&mut session, 1001, "Alice", 50_000);

    feed_s2c(&mut session, &item_sync(8001, ROOM_STALL_SELL, 0, 0, 0));
    feed_s2c(&mut session, &item_sync(9001, ROOM_BAG, 0, 0, 0));
    session.stall_mark_prices(&[(8001, 2_500)]).unwrap();
    assert_eq!(
        session
            .inventory()
            .unwrap()
            .item(8001)
            .unwrap()
            .item
            .stall_price,
        2_500
    );

    // Moving 9001 onto occupied Room 7 cell (0, 0) displaces 8001 to ROOM_SWAP_SCRATCH.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoved(S2cItemMoved::new(
            9001,
            ItemGridCoord::new(ROOM_STALL_SELL, 0, 0),
        )),
    );
    let displaced = session.inventory().unwrap().item(8001).unwrap();
    assert_eq!(displaced.location.room, ROOM_SWAP_SCRATCH);
    assert_eq!(displaced.item.stall_price, 0);
    assert!(!session
        .seller_stall_view()
        .marked_prices
        .contains_key(&8001));

    // Completing the swap into ROOM_BAG preserves stall_price == 0.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoved(S2cItemMoved::new(8001, ItemGridCoord::new(ROOM_BAG, 0, 0))),
    );
    let in_bag = session.inventory().unwrap().item(8001).unwrap();
    assert_eq!(in_bag.location.room, ROOM_BAG);
    assert_eq!(in_bag.item.stall_price, 0);
}
