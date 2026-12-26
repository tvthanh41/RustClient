//! Progression domain state and S2C sync tests (`Momentum`, `Meridian`, `Fair`, `Collection`, `Charm`).

use jx2_protocol::npc::{PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{S2cPlayerAttrSync, S2cPlayerCharmSync, S2cPlayerSaveBlobSync};
use jx2_protocol::ServerPacket;
use jx2_world::{
    CharmState, FairState, MeridianState, NpcTemplateTable, WorldState, WorldSyncHandler,
    COLLECTION_SLOT_COUNT, COLLECTION_SLOT_MAX_BYTES,
};

fn spawn_local_player(world: &mut WorldState, handler: &mut WorldSyncHandler, dw_id: u32) {
    let pkt = S2cNpcNormalSync {
        id: dw_id,
        position: PackedNpcPosition {
            mps_x: 100,
            mps_y: 100,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        kind: 1,
        camp: 1,
        name: "Hero".to_string(),
        ..Default::default()
    };
    handler.handle_packet(world, &ServerPacket::NpcNormalSync(Box::new(pkt)), 1);
    let key = world.get_by_dw_id(dw_id).expect("local player spawned");
    assert!(world.bind_local_player_counterpart(key, dw_id));
}

#[test]
fn momentum_s2c_0x32_sub_0x32_updates_state_notifications_and_cast_context() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut handler = WorldSyncHandler::default();

    assert_eq!(world.momentum_cast_context(), None);
    assert_eq!(world.local_momentum(), 0);

    spawn_local_player(&mut world, &mut handler, 1001);
    assert_eq!(world.momentum_cast_context(), Some(0));

    let pkt_40 = ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
        attr_id: S2cPlayerAttrSync::SUB_MOMENTUM,
        value: 40,
    });
    handler.handle_packet(&mut world, &pkt_40, 2);
    assert_eq!(world.local_momentum(), 40);
    assert_eq!(world.drain_momentum_notifications(), vec![40]);
    assert_eq!(world.momentum_cast_context(), Some(40));

    // Duplicate value produces no additional notification.
    handler.handle_packet(&mut world, &pkt_40, 3);
    assert!(world.drain_momentum_notifications().is_empty());

    let pkt_0 = ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
        attr_id: S2cPlayerAttrSync::SUB_MOMENTUM,
        value: 0,
    });
    handler.handle_packet(&mut world, &pkt_0, 4);
    assert_eq!(world.local_momentum(), 0);
    assert_eq!(world.drain_momentum_notifications(), vec![0]);

    // Unbind clears momentum state back to zero.
    handler.handle_packet(&mut world, &pkt_40, 5);
    assert_eq!(world.local_momentum(), 40);
    world.unbind_local_player_counterpart(true);
    assert_eq!(world.local_momentum(), 0);
    assert!(world.drain_momentum_notifications().is_empty());
    assert_eq!(world.momentum_cast_context(), None);
}

#[test]
fn meridian_task_ids_map_level_zhen_qi_and_four_nodes() {
    let mut world = WorldState::new(NpcTemplateTable::empty());

    assert!(world.apply_meridian_task(2933, 6));
    assert!(world.apply_meridian_task(2934, 12_345));
    assert!(world.apply_meridian_task(2947, 10));
    assert!(world.apply_meridian_task(2948, 20));
    assert!(world.apply_meridian_task(2949, 30));
    assert!(world.apply_meridian_task(2950, 40));

    assert!(!world.apply_meridian_task(2946, 99));
    assert!(!world.apply_meridian_task(2951, 99));

    assert_eq!(
        world.local_meridian(),
        MeridianState {
            level: 6,
            zhen_qi: 12_345,
            node_levels: [10, 20, 30, 40],
        }
    );
}

#[test]
fn fair_task_ids_and_status_update_and_reset() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut handler = WorldSyncHandler::default();
    spawn_local_player(&mut world, &mut handler, 1002);

    assert!(world.apply_fair_task(3510, 12));
    assert!(world.apply_fair_task(3230, 5));
    assert!(!world.apply_fair_task(9999, 1));
    world.set_fair_status(7);

    assert_eq!(
        world.local_fair(),
        FairState {
            level: 12,
            star: 5,
            status: 7,
        }
    );

    world.unbind_local_player_counterpart(true);
    assert_eq!(world.local_fair(), FairState::default());
}

#[test]
fn collection_s2c_0x92_clamps_slots_and_max_bytes() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut handler = WorldSyncHandler::default();

    for slot in 0..COLLECTION_SLOT_COUNT as u8 {
        let mut payload = [0u8; 1024];
        payload[0] = slot + 1;
        payload[1] = 0xaa;
        handler.handle_packet(
            &mut world,
            &ServerPacket::PlayerSaveBlobSync(Box::new(S2cPlayerSaveBlobSync::new(
                slot, 2, payload,
            ))),
            1,
        );
        assert_eq!(world.collection_slot(slot), Some(&payload[..2]));
    }

    // Slot 6 is outside 0..6 and must be ignored.
    let mut ignored = [0u8; 1024];
    ignored[0] = 0x7f;
    handler.handle_packet(
        &mut world,
        &ServerPacket::PlayerSaveBlobSync(Box::new(S2cPlayerSaveBlobSync::new(6, 1, ignored))),
        2,
    );
    assert_eq!(world.collection_slot(6), None);

    // Direct setter truncates payloads exceeding COLLECTION_SLOT_MAX_BYTES.
    let oversized = vec![0x55u8; COLLECTION_SLOT_MAX_BYTES + 128];
    world.set_collection_slot(0, oversized);
    let stored = world.collection_slot(0).expect("slot 0 stored");
    assert_eq!(stored.len(), COLLECTION_SLOT_MAX_BYTES);
    assert!(stored.iter().all(|&b| b == 0x55));

    // Empty slice yields None (and compatibility alias forwards identically).
    world.set_collection_slot(0, Vec::new());
    assert_eq!(world.collection_slot(0), None);
    assert_eq!(world.local_save_blob(0), None);
    assert_eq!(world.local_save_blob(1), world.collection_slot(1));
}

#[test]
fn charm_s2c_0xa4_populates_all_five_categories_total_and_rank_clamped() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut handler = WorldSyncHandler::default();
    spawn_local_player(&mut world, &mut handler, 1003);
    let local_key = world.local_player.expect("bound local player");

    let mut head = [0u8; 20];
    head[0..4].copy_from_slice(&100i32.to_le_bytes());
    head[4..8].copy_from_slice(&(-42i32).to_le_bytes());
    head[8..12].copy_from_slice(&200_000_000i32.to_le_bytes());
    head[12..16].copy_from_slice(&777i32.to_le_bytes());
    head[16..20].copy_from_slice(&(-1i32).to_le_bytes());

    let pkt = ServerPacket::PlayerCharmSync(S2cPlayerCharmSync {
        head,
        charm: 150_000_000,
        tail: 50_000i32.to_le_bytes(),
    });
    handler.handle_packet(&mut world, &pkt, 1);

    let expected = CharmState {
        categories: [100, 0, S2cPlayerCharmSync::MAX_CHARM_SCORE, 777, 0],
        total: S2cPlayerCharmSync::MAX_CHARM_SCORE,
        rank: S2cPlayerCharmSync::MAX_CHARM_RANK,
    };
    assert_eq!(world.local_charm_state(), expected);
    assert_eq!(world.get(local_key).unwrap().charm, expected.total as i32);
}
