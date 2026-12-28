use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::{GameSession, TradeError, TradeNoticeKind, TradeStage, TRADE_CONFIRM_COOLDOWN_MS};
use jx2_item::{
    default_profile_rooms, EquipmentSlot, InventoryLocation, ItemKey, SilverDenomination,
    EQUIP_SLOT_COUNT, MAX_SILVER_COPPER, ROOM_BAG, ROOM_STORAGE, ROOM_TRADE_PARTNER,
    ROOM_TRADE_SELF,
};
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sTradeApplyStart, C2sTradeCmd, C2sTradeGetItem, C2sTradeMoneySync, C2sTradePutItem,
    C2sTradeReplyStart, C2sTradeStateChange, ClientPacket, ItemGridCoord, ProtocolDispatcher,
    S2cBagSilverSync, S2cExchangeMoney, S2cItemRemove, S2cItemSync, S2cNpcPosMinSync,
    S2cStorageSilverSync, S2cSyncWorld, S2cSystemMessageId, S2cTradeApplySync, S2cTradeMoneySync,
    S2cTradeStartSync, S2cTradeStateSync, ServerPacket,
};
use jx2_render::{IsometricCamera, RegionCoord};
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

fn bind_local_player(
    session: &mut GameSession,
    player_id: u32,
    name: &str,
    bag_silver: i32,
    storage_silver: i32,
    anti_addiction: AntiAddictionState,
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
            anti_addiction,
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        })),
    );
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
            kind: 1,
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

#[test]
fn silver_ledger_ignores_anti_addiction_and_applies_live_updates() {
    let mut session = new_configured_session();
    bind_local_player(
        &mut session,
        1001,
        "Hero",
        125_403,
        9_999_999,
        AntiAddictionState {
            kind: 1,
            value_lo: 18_000,
            value_hi: 99_999,
        },
    );

    let ledger = session.silver_ledger();
    assert_eq!(ledger.bag_silver(), 125_403);
    assert_eq!(ledger.storage_silver(), 9_999_999);
    assert_eq!(
        ledger.bag_denomination(),
        SilverDenomination {
            gold: 12,
            silver: 54,
            copper: 3,
        }
    );
    assert_eq!(session.trade_view().bag_silver, 125_403);

    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync::new(200_000)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::StorageSilverSync(S2cStorageSilverSync::new(10_500_000)),
    );
    assert_eq!(session.silver_ledger().bag_silver(), 200_000);
    assert_eq!(session.silver_ledger().storage_silver(), 10_500_000);

    feed_s2c(
        &mut session,
        &ServerPacket::ExchangeMoney(S2cExchangeMoney::new(ROOM_BAG, ROOM_STORAGE, 50_000)),
    );
    assert_eq!(session.silver_ledger().bag_silver(), 150_000);
    assert_eq!(session.silver_ledger().storage_silver(), 10_550_000);

    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync::new(MAX_SILVER_COPPER + 777)),
    );
    assert_eq!(session.silver_ledger().bag_silver(), MAX_SILVER_COPPER);
}

#[test]
fn happy_path_trade_enforces_lock_latch_and_6s_confirm_cooldown() {
    let mut session = new_configured_session();
    bind_local_player(
        &mut session,
        1001,
        "Alice",
        500_000,
        100_000,
        AntiAddictionState::default(),
    );
    spawn_aoi_player(&mut session, 2002, "Bob");
    feed_s2c(&mut session, &item_sync(5001, ROOM_BAG, 1, 2, 0));
    feed_s2c(&mut session, &item_sync(5002, ROOM_BAG, 2, 2, 0));
    let _ = session.drain_outbound_packets();

    // 1. Incoming invite S2C 0x46 -> InvitePrompt -> reply_trade(true) emits C2S 0x35(1).
    feed_s2c(
        &mut session,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(2002)),
    );
    assert_eq!(
        session.trade_view().stage,
        TradeStage::InvitePrompt {
            requester_dw_id: 2002,
            requester_name: "Bob".to_string(),
        }
    );
    let reply = session.reply_trade(true).expect("accept invite");
    assert_eq!(reply, C2sTradeReplyStart::new(true, 2002));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Trade(C2sTradeCmd::ReplyStart(reply))]
    );

    // 2. S2C 0x45 opens Active trade with cleared Room 5/6.
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(60, 2002)),
    );
    assert!(matches!(
        session.trade_view().stage,
        TradeStage::Active {
            partner_dw_id: 2002,
            partner_level: 60,
            ..
        }
    ));

    // 3. Offer put/get + silver validation.
    assert_eq!(
        session.trade_set_silver(500_001),
        Err(TradeError::InvalidSilverAmount)
    );
    assert_eq!(
        session.trade_set_silver(-1),
        Err(TradeError::InvalidSilverAmount)
    );

    let put1 = session
        .trade_put_item(1, 2, 0, 0)
        .expect("put bag (1,2) into trade (0,0)");
    assert_eq!(put1, C2sTradePutItem::new(ROOM_BAG, 1, 2, 0, 0));
    assert_eq!(
        session.trade_put_item(1, 2, 1, 0),
        Err(TradeError::ItemAlreadyOffered)
    );
    assert_eq!(
        session.trade_put_item(2, 2, 0, 0),
        Err(TradeError::SlotOccupied)
    );
    let get1 = session.trade_get_item(0, 0).expect("remove offered item");
    assert_eq!(get1, C2sTradeGetItem::new(0, 0));
    let put2 = session
        .trade_put_item(1, 2, 1, 1)
        .expect("re-offer into (1,1)");
    let set_silver = session.trade_set_silver(120_000).expect("set self silver");
    assert_eq!(set_silver, C2sTradeMoneySync::new(120_000));

    let view = session.trade_view();
    assert_eq!(view.self_items.len(), 1);
    assert_eq!((view.self_items[0].x, view.self_items[0].y), (1, 1));
    assert_eq!(view.self_items[0].item.id, 5001);
    assert_eq!(view.self_silver, 120_000);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![
            ClientPacket::Trade(C2sTradeCmd::PutItem(put1)),
            ClientPacket::Trade(C2sTradeCmd::GetItem(get1)),
            ClientPacket::Trade(C2sTradeCmd::PutItem(put2)),
            ClientPacket::Trade(C2sTradeCmd::MoneySync(set_silver)),
        ]
    );

    // 4. Partner item (Room 6, stall_price propagated), partner item remove, and partner silver (0x48).
    feed_s2c(
        &mut session,
        &item_sync(6001, ROOM_TRADE_PARTNER, 0, 0, 42_000),
    );
    assert_eq!(session.trade_view().partner_items.len(), 1);
    assert_eq!(
        session.trade_view().partner_items[0].item.stall_price(),
        42_000
    );
    assert_eq!(
        session.trade_view().confirm_cooldown_remaining_ms,
        TRADE_CONFIRM_COOLDOWN_MS
    );

    session.advance_clock_ms(3_000);
    assert_eq!(session.trade_view().confirm_cooldown_remaining_ms, 3_000);

    // Partner removes Room 6 item -> resets 6s timer.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 6001 }),
    );
    assert!(session.trade_view().partner_items.is_empty());
    assert_eq!(
        session.trade_view().confirm_cooldown_remaining_ms,
        TRADE_CONFIRM_COOLDOWN_MS
    );

    // Partner adds another item and updates silver -> resets 6s timer.
    feed_s2c(
        &mut session,
        &item_sync(6002, ROOM_TRADE_PARTNER, 2, 4, 88_000),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::TradeMoneySync(S2cTradeMoneySync::new(75_000)),
    );
    assert_eq!(session.trade_view().partner_silver, 75_000);
    assert_eq!(
        session.trade_view().confirm_cooldown_remaining_ms,
        TRADE_CONFIRM_COOLDOWN_MS
    );

    // 5. Local lock latches self_locked (no server echo) and blocks further edits.
    let lock_pkt = session.trade_lock().expect("lock trade");
    assert_eq!(
        lock_pkt,
        C2sTradeStateChange::new(C2sTradeStateChange::STATE_LOCK)
    );
    assert!(session.trade_view().self_locked);
    assert_eq!(
        session.trade_put_item(2, 2, 0, 0),
        Err(TradeError::SelfAlreadyLocked)
    );
    assert_eq!(
        session.trade_get_item(1, 1),
        Err(TradeError::SelfAlreadyLocked)
    );
    assert_eq!(
        session.trade_set_silver(10_000),
        Err(TradeError::SelfAlreadyLocked)
    );
    assert_eq!(session.trade_lock(), Err(TradeError::SelfAlreadyLocked));
    assert_eq!(session.trade_confirm(), Err(TradeError::PartnerNotLocked));
    let _ = session.drain_outbound_packets();

    // 6. Partner locks (S2C 0x47(1)) -> resets 6s cooldown.
    session.advance_clock_ms(4_000);
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStateSync(S2cTradeStateSync::new(
            S2cTradeStateSync::STATE_PARTNER_LOCKED,
        )),
    );
    assert!(session.trade_view().partner_locked);
    assert_eq!(
        session.trade_view().confirm_cooldown_remaining_ms,
        TRADE_CONFIRM_COOLDOWN_MS
    );

    // 7. Confirm rejected at 5_999 ms with 0 packets emitted, succeeds at 6_000 ms.
    session.advance_clock_ms(5_999);
    assert_eq!(
        session.trade_confirm(),
        Err(TradeError::ConfirmCooldownActive { remaining_ms: 1 })
    );
    assert!(session.drain_outbound_packets().is_empty());

    session.advance_clock_ms(1);
    let confirm_pkt = session
        .trade_confirm()
        .expect("confirm succeeds at 6_000 ms");
    assert_eq!(
        confirm_pkt,
        C2sTradeStateChange::new(C2sTradeStateChange::STATE_CONFIRM)
    );
    assert!(session.trade_view().self_confirmed);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Trade(C2sTradeCmd::StateChange(confirm_pkt))]
    );

    // 8. Partner confirms, server commits and closes trade, syncs Room 2 & silver, emits S2C 0x42(0x07).
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStateSync(S2cTradeStateSync::new(
            S2cTradeStateSync::STATE_PARTNER_CONFIRMED,
        )),
    );
    assert!(session.trade_view().partner_confirmed);

    feed_s2c(
        &mut session,
        &ServerPacket::TradeStateSync(S2cTradeStateSync::new(S2cTradeStateSync::STATE_CLOSE)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 5001 }),
    );
    feed_s2c(&mut session, &item_sync(6002, ROOM_BAG, 0, 0, 0));
    feed_s2c(
        &mut session,
        &ServerPacket::BagSilverSync(S2cBagSilverSync::new(455_000)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageId(S2cSystemMessageId::new(0x07)),
    );

    let final_view = session.trade_view();
    assert_eq!(final_view.stage, TradeStage::Idle);
    assert!(final_view.self_items.is_empty());
    assert!(final_view.partner_items.is_empty());
    assert_eq!(final_view.bag_silver, 455_000);
    assert_eq!(
        final_view.last_notice.as_ref().map(|n| (n.msg_id, n.kind)),
        Some((0x07, TradeNoticeKind::Success))
    );
    let inv = session.inventory().unwrap();
    assert!(inv.item(5001).is_none());
    assert_eq!(
        inv.item(6002).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0,
        }
    );
    assert!(inv
        .room_view(ROOM_TRADE_SELF)
        .unwrap()
        .cells
        .iter()
        .all(Option::is_none));
    assert!(inv
        .room_view(ROOM_TRADE_PARTNER)
        .unwrap()
        .cells
        .iter()
        .all(Option::is_none));
}

#[test]
fn cancel_decline_busy_auto_decline_and_failure_rollback() {
    let mut session = new_configured_session();
    bind_local_player(
        &mut session,
        1001,
        "Alice",
        250_000,
        0,
        AntiAddictionState::default(),
    );
    spawn_aoi_player(&mut session, 2002, "Bob");
    spawn_aoi_player(&mut session, 3003, "Carol");
    feed_s2c(&mut session, &item_sync(5001, ROOM_BAG, 0, 0, 0));
    let _ = session.drain_outbound_packets();

    // 1. Outgoing invite declined: request_trade -> S2C 0x42(0x44e).
    let req = session.request_trade(2002).expect("request_trade");
    assert_eq!(req, C2sTradeApplyStart::new(2002));
    assert_eq!(
        session.trade_view().stage,
        TradeStage::InviteSent { target_dw_id: 2002 }
    );
    let _ = session.drain_outbound_packets();

    feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageId(S2cSystemMessageId::new(0x44e)),
    );
    assert_eq!(session.trade_view().stage, TradeStage::Idle);
    assert_eq!(
        session.trade_view().last_notice.as_ref().map(|n| n.kind),
        Some(TradeNoticeKind::InviteDeclined)
    );

    // 2. Active trade: busy auto-decline on S2C 0x46 -> C2S 0x35(0), then local cancel -> C2S 0x39(0).
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, 2002)),
    );
    session.trade_put_item(0, 0, 0, 0).expect("put item");
    let _ = session.drain_outbound_packets();

    feed_s2c(
        &mut session,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(3003)),
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Trade(C2sTradeCmd::ReplyStart(
            C2sTradeReplyStart::new(false, 3003)
        ))]
    );
    assert!(matches!(
        session.trade_view().stage,
        TradeStage::Active { .. }
    ));

    let cancel_pkt = session.trade_cancel().expect("cancel trade");
    assert_eq!(
        cancel_pkt,
        C2sTradeStateChange::new(C2sTradeStateChange::STATE_CANCEL)
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Trade(C2sTradeCmd::StateChange(cancel_pkt))]
    );
    feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageId(S2cSystemMessageId::new(0x0a)),
    );
    assert_eq!(session.trade_view().stage, TradeStage::Idle);
    assert_eq!(
        session.trade_view().last_notice.as_ref().map(|n| n.kind),
        Some(TradeNoticeKind::SelfCancelled)
    );
    // Offered item remains safely in Room 2 Bag.
    assert_eq!(
        session.inventory().unwrap().item(5001).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0,
        }
    );

    // 3. Failure rollback (S2C 0x47(0) + S2C 0x42(0x0c) overweight & 0x0e bag full).
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, 2002)),
    );
    session.trade_put_item(0, 0, 1, 2).expect("offer item");
    feed_s2c(&mut session, &item_sync(6010, ROOM_TRADE_PARTNER, 0, 0, 0));
    let _ = session.drain_outbound_packets();

    feed_s2c(
        &mut session,
        &ServerPacket::TradeStateSync(S2cTradeStateSync::new(S2cTradeStateSync::STATE_CLOSE)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageId(S2cSystemMessageId::new(0x0c)),
    );
    assert_eq!(session.trade_view().stage, TradeStage::Idle);
    assert!(session.trade_view().partner_items.is_empty());
    assert!(session.inventory().unwrap().item(6010).is_none());
    assert!(session.inventory().unwrap().item(5001).is_some());
    assert_eq!(
        session.trade_view().last_notice.as_ref().map(|n| n.kind),
        Some(TradeNoticeKind::Overweight)
    );

    feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageId(S2cSystemMessageId::new(0x0e)),
    );
    assert_eq!(
        session.trade_view().last_notice.as_ref().map(|n| n.kind),
        Some(TradeNoticeKind::BagFull)
    );

    // 4. Stalling player auto-declines incoming trade S2C 0x46 even when trade stage is Idle.
    feed_s2c(
        &mut session,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: 1001,
            position: PackedNpcPosition {
                mps_x: 3 * 512 + 128,
                mps_y: 3 * 1024 + 128,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 0x1100, // hint=1 (stall_state), val8=1
            flags2: 0,
        }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(3003)),
    );
    assert_eq!(session.trade_view().stage, TradeStage::Idle);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Trade(C2sTradeCmd::ReplyStart(
            C2sTradeReplyStart::new(false, 3003)
        ))]
    );
}

#[test]
fn update_simulated_advances_trade_cooldown_clock() {
    let mut session = new_configured_session();
    bind_local_player(
        &mut session,
        1001,
        "Alice",
        100_000,
        0,
        AntiAddictionState::default(),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, 2002)),
    );
    session.trade_lock().expect("self lock");
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStateSync(S2cTradeStateSync::new(
            S2cTradeStateSync::STATE_PARTNER_LOCKED,
        )),
    );
    let _ = session.drain_outbound_packets();

    let camera = IsometricCamera::new(1024, 768);
    let base = Instant::now();
    let _ = session.update_simulated(Duration::from_millis(5_999), base, &camera);
    assert_eq!(
        session.trade_confirm(),
        Err(TradeError::ConfirmCooldownActive { remaining_ms: 1 })
    );

    let _ = session.update_simulated(
        Duration::from_millis(1),
        base + Duration::from_millis(6_000),
        &camera,
    );
    assert!(session.trade_confirm().is_ok());
}

#[test]
fn invite_sent_is_transient_and_blocks_only_when_busy_or_prompting_or_active() {
    let mut session = new_configured_session();
    bind_local_player(
        &mut session,
        1001,
        "Alice",
        100_000,
        0,
        AntiAddictionState::default(),
    );
    spawn_aoi_player(&mut session, 2002, "Bob");
    spawn_aoi_player(&mut session, 3003, "Carol");
    let _ = session.drain_outbound_packets();

    // 1. Re-inviting while in InviteSent overwrites target cleanly (no deadlock).
    let req1 = session.request_trade(2002).expect("first invite");
    assert_eq!(req1, C2sTradeApplyStart::new(2002));
    assert_eq!(
        session.trade_view().stage,
        TradeStage::InviteSent { target_dw_id: 2002 }
    );

    let req2 = session
        .request_trade(3003)
        .expect("re-invite while InviteSent must succeed");
    assert_eq!(req2, C2sTradeApplyStart::new(3003));
    assert_eq!(
        session.trade_view().stage,
        TradeStage::InviteSent { target_dw_id: 3003 }
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![
            ClientPacket::Trade(C2sTradeCmd::ApplyStart(req1)),
            ClientPacket::Trade(C2sTradeCmd::ApplyStart(req2)),
        ]
    );

    // 2. Incoming S2C 0x46 while in InviteSent transitions to InvitePrompt without auto-declining.
    feed_s2c(
        &mut session,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(2002)),
    );
    assert_eq!(
        session.trade_view().stage,
        TradeStage::InvitePrompt {
            requester_dw_id: 2002,
            requester_name: "Bob".to_string(),
        }
    );
    assert!(session.drain_outbound_packets().is_empty());

    // 3. InvitePrompt blocks outgoing invite and auto-declines additional incoming S2C 0x46.
    assert_eq!(session.request_trade(3003), Err(TradeError::Busy));
    feed_s2c(
        &mut session,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(3003)),
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Trade(C2sTradeCmd::ReplyStart(
            C2sTradeReplyStart::new(false, 3003)
        ))]
    );

    // 4. Active blocks outgoing invite and auto-declines incoming S2C 0x46.
    session.reply_trade(false).expect("decline prompt");
    let _ = session.drain_outbound_packets();
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, 2002)),
    );
    assert_eq!(session.request_trade(3003), Err(TradeError::Busy));
    feed_s2c(
        &mut session,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(3003)),
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Trade(C2sTradeCmd::ReplyStart(
            C2sTradeReplyStart::new(false, 3003)
        ))]
    );
}

#[test]
fn sync_world_clears_trade_rooms_across_same_character_reload() {
    let mut session = new_configured_session();
    bind_local_player(
        &mut session,
        1001,
        "Alice",
        100_000,
        0,
        AntiAddictionState::default(),
    );
    spawn_aoi_player(&mut session, 2002, "Bob");
    feed_s2c(&mut session, &item_sync(5001, ROOM_BAG, 0, 0, 0));

    feed_s2c(
        &mut session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, 2002)),
    );
    feed_s2c(&mut session, &item_sync(5002, ROOM_TRADE_SELF, 0, 0, 0));
    feed_s2c(&mut session, &item_sync(6001, ROOM_TRADE_PARTNER, 1, 1, 0));
    assert_eq!(session.trade_view().self_items.len(), 1);
    assert_eq!(session.trade_view().partner_items.len(), 1);

    // Map transition (SyncWorld) followed by same-character PlayerNormalSync (owner_dw_id == 1001).
    bind_local_player(
        &mut session,
        1001,
        "Alice",
        100_000,
        0,
        AntiAddictionState::default(),
    );

    let view = session.trade_view();
    assert_eq!(view.stage, TradeStage::Idle);
    assert!(view.self_items.is_empty());
    assert!(view.partner_items.is_empty());
    let inv = session.inventory().unwrap();
    assert!(inv.item(5001).is_some());
    assert!(inv.item(5002).is_none());
    assert!(inv.item(6001).is_none());
    assert!(inv
        .room_view(ROOM_TRADE_SELF)
        .unwrap()
        .cells
        .iter()
        .all(Option::is_none));
    assert!(inv
        .room_view(ROOM_TRADE_PARTNER)
        .unwrap()
        .cells
        .iter()
        .all(Option::is_none));
}

#[test]
fn trade_start_zero_auto_reject_notices_and_invalid_locations() {
    let mut session = new_configured_session();
    bind_local_player(
        &mut session,
        1001,
        "Alice",
        100_000,
        0,
        AntiAddictionState::default(),
    );
    spawn_aoi_player(&mut session, 2002, "Bob");
    feed_s2c(&mut session, &item_sync(5001, ROOM_BAG, 0, 0, 0));
    let _ = session.drain_outbound_packets();

    // 1. S2C 0x45(0) closes active trade and clears Room 5/6.
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, 2002)),
    );
    feed_s2c(&mut session, &item_sync(5002, ROOM_TRADE_SELF, 0, 0, 0));
    feed_s2c(&mut session, &item_sync(6001, ROOM_TRADE_PARTNER, 0, 0, 0));
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(0, 0)),
    );
    let closed_view = session.trade_view();
    assert_eq!(closed_view.stage, TradeStage::Idle);
    assert!(closed_view.self_items.is_empty());
    assert!(closed_view.partner_items.is_empty());
    let inv = session.inventory().unwrap();
    assert!(inv
        .room_view(ROOM_TRADE_SELF)
        .unwrap()
        .cells
        .iter()
        .all(Option::is_none));
    assert!(inv
        .room_view(ROOM_TRADE_PARTNER)
        .unwrap()
        .cells
        .iter()
        .all(Option::is_none));

    // 2. set_trade_auto_reject(true) auto-declines S2C 0x46 while Idle.
    session.set_trade_auto_reject(true);
    assert!(session.trade_auto_reject());
    feed_s2c(
        &mut session,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(2002)),
    );
    assert_eq!(session.trade_view().stage, TradeStage::Idle);
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Trade(C2sTradeCmd::ReplyStart(
            C2sTradeReplyStart::new(false, 2002)
        ))]
    );

    session.set_trade_auto_reject(false);
    assert!(!session.trade_auto_reject());

    // 3. S2C 0x42(0x1b) clears InviteSent and records BusyOrInvalid; S2C 0x42(0x0b) records PartnerCancelled.
    session.request_trade(2002).expect("request trade");
    let _ = session.drain_outbound_packets();
    feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageId(S2cSystemMessageId::new(0x1b)),
    );
    assert_eq!(session.trade_view().stage, TradeStage::Idle);
    assert_eq!(
        session
            .trade_view()
            .last_notice
            .as_ref()
            .map(|n| (n.msg_id, n.kind)),
        Some((0x1b, TradeNoticeKind::BusyOrInvalid))
    );

    feed_s2c(
        &mut session,
        &ServerPacket::SystemMessageId(S2cSystemMessageId::new(0x0b)),
    );
    assert_eq!(
        session
            .trade_view()
            .last_notice
            .as_ref()
            .map(|n| (n.msg_id, n.kind)),
        Some((0x0b, TradeNoticeKind::PartnerCancelled))
    );

    // 4. trade_put_item and trade_get_item invalid-location rejections emit 0 packets.
    feed_s2c(
        &mut session,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, 2002)),
    );
    assert_eq!(
        session.trade_put_item(10, 0, 0, 0),
        Err(TradeError::InvalidLocation)
    );
    assert_eq!(
        session.trade_put_item(0, 20, 0, 0),
        Err(TradeError::InvalidLocation)
    );
    assert_eq!(
        session.trade_put_item(0, 0, 3, 0),
        Err(TradeError::InvalidLocation)
    );
    assert_eq!(
        session.trade_put_item(0, 0, 0, 5),
        Err(TradeError::InvalidLocation)
    );
    assert_eq!(
        session.trade_get_item(3, 0),
        Err(TradeError::InvalidLocation)
    );
    assert_eq!(
        session.trade_get_item(0, 5),
        Err(TradeError::InvalidLocation)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn trade_yinpiao_and_special_currency_state_gates_locks_and_resets_cooldown() {
    use jx2_app::{TradeSessionState, TRADE_CONFIRM_COOLDOWN_MS};

    let mut trade = TradeSessionState::default();
    trade.on_trade_start(50, 2002, "Partner".to_owned(), 1_000);

    // Without balance caps (U-1), self offers are rejected and balances project as None.
    assert_eq!(
        trade.set_self_high_yinpiao(1),
        Err(TradeError::InvalidSilverAmount)
    );
    let view_none = trade.project_view(None, 0, 1_000);
    assert_eq!(view_none.self_high_yinpiao_balance, None);
    assert_eq!(view_none.self_low_yinpiao_balance, None);
    assert_eq!(view_none.self_special_currency_balance, None);

    // With balance caps set, self offers validate bounds and partner updates reset the 6s cooldown.
    trade.set_extra_currency_balances(Some(10), Some(20), Some(5));
    assert_eq!(trade.set_self_high_yinpiao(4), Ok(4));
    assert_eq!(trade.set_self_low_yinpiao(12), Ok(12));
    assert_eq!(trade.set_self_special_currency(3), Ok(3));
    assert_eq!(
        trade.set_self_high_yinpiao(11),
        Err(TradeError::InvalidSilverAmount)
    );

    trade.on_partner_high_yinpiao_changed(2, 2_000);
    assert_eq!(
        trade.confirm_cooldown_remaining_ms(2_000),
        TRADE_CONFIRM_COOLDOWN_MS
    );
    trade.on_partner_low_yinpiao_changed(7, 3_000);
    assert_eq!(
        trade.confirm_cooldown_remaining_ms(3_000),
        TRADE_CONFIRM_COOLDOWN_MS
    );
    trade.on_partner_special_currency_changed(1, 4_000);
    assert_eq!(
        trade.confirm_cooldown_remaining_ms(4_000),
        TRADE_CONFIRM_COOLDOWN_MS
    );

    let view_active = trade.project_view(None, 0, 4_500);
    assert_eq!(view_active.self_high_yinpiao, 4);
    assert_eq!(view_active.self_low_yinpiao, 12);
    assert_eq!(view_active.self_special_currency, 3);
    assert_eq!(view_active.partner_high_yinpiao, 2);
    assert_eq!(view_active.partner_low_yinpiao, 7);
    assert_eq!(view_active.partner_special_currency, 1);
    assert_eq!(view_active.self_high_yinpiao_balance, Some(10));
    assert_eq!(view_active.self_low_yinpiao_balance, Some(20));
    assert_eq!(view_active.self_special_currency_balance, Some(5));
    assert_eq!(
        view_active.confirm_cooldown_remaining_ms,
        TRADE_CONFIRM_COOLDOWN_MS - 500
    );

    // Self lock blocks further extra-currency edits.
    trade.latch_lock().expect("lock");
    assert_eq!(
        trade.set_self_high_yinpiao(1),
        Err(TradeError::SelfAlreadyLocked)
    );
    assert_eq!(
        trade.set_self_low_yinpiao(1),
        Err(TradeError::SelfAlreadyLocked)
    );
    assert_eq!(
        trade.set_self_special_currency(1),
        Err(TradeError::SelfAlreadyLocked)
    );

    // Trade close resets all extra offer fields to 0.
    assert!(trade.on_trade_state(0, 5_000));
    let view_closed = trade.project_view(None, 0, 5_000);
    assert_eq!(view_closed.self_high_yinpiao, 0);
    assert_eq!(view_closed.self_low_yinpiao, 0);
    assert_eq!(view_closed.self_special_currency, 0);
    assert_eq!(view_closed.partner_high_yinpiao, 0);
    assert_eq!(view_closed.partner_low_yinpiao, 0);
    assert_eq!(view_closed.partner_special_currency, 0);
}

#[test]
fn trade_session_extra_currency_c2s_0x26_and_s2c_0x32_roundtrip() {
    let mut session = new_configured_session();
    bind_local_player(
        &mut session,
        1001,
        "HeroA",
        50_000,
        0,
        AntiAddictionState::default(),
    );
    spawn_aoi_player(&mut session, 2002, "PartnerB");
    let _ = session.drain_outbound_packets();

    let trade_start = ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, 2002));
    feed_s2c(&mut session, &trade_start);
    let view = session.trade_view();
    assert_eq!(view.self_high_yinpiao_balance, None);
    assert_eq!(view.self_low_yinpiao_balance, None);
    assert_eq!(view.self_special_currency_balance, None);
    assert_eq!(
        session.trade_set_high_yinpiao(1),
        Err(TradeError::InvalidSilverAmount)
    );

    session.trade_set_extra_currency_balances(Some(10), Some(20), Some(5));
    let _ = session.drain_outbound_packets();
    session
        .trade_set_high_yinpiao(4)
        .expect("offer high Yinpiao");
    session
        .trade_set_low_yinpiao(12)
        .expect("offer low Yinpiao");
    session
        .trade_set_special_currency(3)
        .expect("offer special currency");
    let notify_packets: Vec<_> = session
        .drain_outbound_packets()
        .into_iter()
        .filter(|packet| matches!(packet, ClientPacket::Notify(_)))
        .collect();
    assert_eq!(
        notify_packets,
        vec![
            ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(
                jx2_protocol::C2sNotify::new(0x18, 4)
            )),
            ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(
                jx2_protocol::C2sNotify::new(0x19, 12)
            )),
            ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(
                jx2_protocol::C2sNotify::new(0x2e, 3)
            )),
        ]
    );
    assert_eq!(
        session.trade_set_high_yinpiao(11),
        Err(TradeError::InvalidSilverAmount)
    );
    assert!(!session
        .drain_outbound_packets()
        .into_iter()
        .any(|packet| matches!(packet, ClientPacket::Notify(_))));

    for (attr_id, value) in [(0x1e, 2), (0x1f, 7), (0x2f, 1)] {
        feed_s2c(
            &mut session,
            &ServerPacket::PlayerAttrSync(jx2_protocol::player::S2cPlayerAttrSync {
                attr_id,
                value,
            }),
        );
    }
    let view = session.trade_view();
    assert_eq!(view.partner_high_yinpiao, 2);
    assert_eq!(view.partner_low_yinpiao, 7);
    assert_eq!(view.partner_special_currency, 1);
    assert_eq!(
        view.confirm_cooldown_remaining_ms,
        TRADE_CONFIRM_COOLDOWN_MS
    );

    feed_s2c(&mut session, &trade_start);
    let view = session.trade_view();
    assert_eq!(view.self_high_yinpiao_balance, None);
    assert_eq!(view.self_low_yinpiao_balance, None);
    assert_eq!(view.self_special_currency_balance, None);
}
