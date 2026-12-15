//! Wire-decoded sync coverage for `S2C 0x3A` (`S2cPlayerPkSync`) and `LocalPkState`
//! lifecycle across `0x22`, `0x23`, and `0x3A` (TASK-11-06-59).

use jx2_protocol::combat::S2cPlayerPkSync;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{EncodePacket, PacketWriter, ProtocolDispatcher};
use jx2_world::{LocalPkRelationView, NpcTemplateTable, WorldState, WorldSyncHandler};

fn deliver_wire<P: EncodePacket>(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    pkt: &P,
    tick: u64,
) {
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode S2C packet");
    let packet = dispatcher
        .decode_s2c(writer.as_slice())
        .expect("decode S2C packet");
    sync.handle_packet(world, &packet, tick);
}

fn sync_world(subworld_id: u32) -> S2cSyncWorld {
    S2cSyncWorld {
        subworld_id,
        region_id: 0,
        weather: 0,
        reserved: [0; 4],
    }
}

fn player_normal(player_id: u32) -> S2cPlayerNormalSync {
    S2cPlayerNormalSync {
        player_id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 40,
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
        field_1f: 100,
        life: 100,
        field_27: 0,
        mana: 50,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 100 * 32,
        map_y: 100 * 32,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: format!("Player{player_id}"),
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
    }
}

fn pk_sub3_payload(mode: u8, id: u32) -> Vec<u8> {
    let mut payload = Vec::with_capacity(5);
    payload.push(mode);
    payload.extend_from_slice(&id.to_le_bytes());
    payload
}

fn pk_sub4_payload(active: u8, value: u32) -> Vec<u8> {
    let mut payload = Vec::with_capacity(5);
    payload.push(active);
    payload.extend_from_slice(&value.to_le_bytes());
    payload
}

#[test]
fn pk_sync_0x3a_tracks_enmity_exercise_and_lifecycle() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();

    deliver_wire(&mut dispatcher, &mut sync, &mut world, &sync_world(1), 0);

    // 1. Before 0x23: local_pk_relation_view() is Unavailable.
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Unavailable
    );

    // 2. After 0x23 bind: Authoritative zeroed Row-9 fields.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(201),
        1,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: false,
        }
    );

    // 3. Sub-cmd 3 mode 1 -> mode 1 duplicate ignored -> mode 2 -> mode 0 clear.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(1, 7001)),
        2,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 1,
            enmity_target_id: 7001,
            exercise_active: false,
        }
    );

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(1, 8888)),
        3,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 1,
            enmity_target_id: 7001,
            exercise_active: false,
        }
    );

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(2, 7001)),
        4,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 2,
            enmity_target_id: 7001,
            exercise_active: false,
        }
    );

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(0, 0)),
        5,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: false,
        }
    );

    // 4. Sub-cmd 3 mode 2 followed by sub-cmd 4 clears enmity and toggles exercise_active.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(2, 7002)),
        6,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(4, pk_sub4_payload(1, 7002)),
        7,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: true,
        }
    );

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(4, pk_sub4_payload(0, 0)),
        8,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: false,
        }
    );

    // 5. Sub-cmds 1, 2, 5 and malformed short payloads (< 5 bytes for 3/4) leave Row-9 untouched.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(2, 7003)),
        9,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(1, vec![0x21]),
        10,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(2, pk_sub3_payload(1, 9001)),
        11,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(5, vec![3]),
        12,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, vec![0, 1, 2, 3]),
        13,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(4, vec![1, 2, 3, 4]),
        14,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 2,
            enmity_target_id: 7003,
            exercise_active: false,
        }
    );

    // 6a. Detached counterpart + sub-cmd 2 (spar notice) preserves Authoritative across same-ID 0x23 rebind.
    world.unbind_local_player_counterpart(false);
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Unavailable
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(2, pk_sub3_payload(1, 9002)),
        16,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(201),
        17,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 2,
            enmity_target_id: 7003,
            exercise_active: false,
        }
    );

    // 6b. Detached counterpart + sub-cmd 3 downgrades retained local_pk to Unavailable even after
    //     same-ID 0x23 rebind; sub-cmd 4 later restores Authoritative deterministically.
    world.unbind_local_player_counterpart(false);
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(0, 0)),
        19,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(201),
        20,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Unavailable
    );

    // Sub-cmd 3 mode 1 while Unavailable must remain Unavailable.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(1, 7004)),
        21,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Unavailable
    );

    // Sub-cmd 4 sets all three Row-9 fields deterministically and restores Authoritative.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(4, pk_sub4_payload(1, 7005)),
        22,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: true,
        }
    );

    // 6c. Different-ID 0x23 re-initializes fresh Authoritative zeros.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(202),
        23,
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: false,
        }
    );
}

#[test]
fn pk_sync_0x3a_sub2_invite_sub4_spar_target_and_c2s_0x2b_builders() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();

    deliver_wire(&mut dispatcher, &mut sync, &mut world, &sync_world(1), 0);
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(301),
        1,
    );

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::invite_spar(0, 8842),
        2,
    );
    assert_eq!(
        world.local_pk_state().pending_spar_invite_npc_id(),
        Some(8842)
    );
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: false,
        }
    );

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::exercise(true, 9915, None),
        3,
    );
    assert_eq!(world.local_pk_state().spar_target_id(), Some(9915));

    // Deactivating exercise clears spar_target_id (`[pk+0x40] = 0`, `0x0053cd90..0x0053cdab`).
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::exercise(false, 9915, None),
        4,
    );
    assert_eq!(world.local_pk_state().spar_target_id(), Some(0));
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Authoritative {
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: false,
        }
    );

    let mode_pkt = jx2_world::build_pk_mode_packet(1, 2);
    assert_eq!(
        mode_pkt,
        jx2_protocol::combat::C2sPkCommand::switch_mode(1, 2)
    );
    let enmity_pkt = jx2_world::build_enmity_pk_packet(42, true);
    assert_eq!(
        enmity_pkt,
        jx2_protocol::combat::C2sPkCommand::apply_enmity(42, true)
    );
    let spar_pkt = jx2_world::build_exercise_pk_packet(8842, 0);
    assert_eq!(
        spar_pkt,
        jx2_protocol::combat::C2sPkCommand::exercise(8842, 0)
    );
}
