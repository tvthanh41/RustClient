//! Custom-camp relation tests (TASK-11-06-34, TASK-11-06-49).
//! Evidence: `docs/evidence/custom-camp-relation-routing.md`.
//! Shared fixtures: `relation_common`.

#[allow(dead_code)]
mod relation_common;

use jx2_world::{evaluate_verified_prefix, NpcDoing, NpcKind, RelationContext, RelationOutcome};

use relation_common::{npc_normal_packet_with_custom, test_entity};

#[test]
fn custom_camp_relation_uses_authoritative_inputs() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{NpcTemplateTable, RelationRaw, WorldState, WorldSyncHandler};

    let ctx = RelationContext::without_peace();
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );

    // 1. Packet set: deliberately different camp / current_camp / custom-camp.
    // Viewer camp 1 -> current 1; target camp 5 -> current 5; customs 111/222
    // differ from both camps and from each current_camp.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 111),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 0, 0, [0; 5], 0, 222),
        2,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer spawned");
    let target_key = world.get_by_dw_id(5002).expect("target spawned");
    let viewer = world.get(viewer_key).expect("viewer entity");
    assert_eq!(viewer.camp, 1);
    assert_eq!(viewer.current_camp, 1);
    assert_eq!(viewer.custom_camp, Some(111));
    let target = world.get(target_key).expect("target entity");
    assert_eq!(target.camp, 5);
    assert_eq!(target.current_camp, 5);
    assert_eq!(target.custom_camp, Some(222));

    // Absent ordered pair (111,222) queries as 1, then continues past the
    // custom gates into Task-35 social routing: Monster vs Monster stays
    // ConservativeUnknown (no fabricated hostility from matching camps or
    // base-table value 8).
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "absent custom pair must continue to Task-35 routing, not fabricate a word"
    );

    // 2. Asymmetric insert: (111,222)=4, reverse (222,111) stays absent.
    world.update_custom_camp_entry(111, 222, 4);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "custom result 4 with standing target must return literal raw 0x4"
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(target_key), Some(viewer_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "reverse ordered pair (222,111) is a distinct absent entry, not 0x4"
    );

    // Custom result 4 observes the target doing gate: defeated target -> 0x10.
    // `state_byte 5` maps to `SendCommand` 8 -> `NpcDoing::Death` (raw doing 5)
    // via `INITIAL_DOING_TABLE[5]`; `state_byte 8` would map to no command.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 5, 0, [0; 5], 0, 222),
        3,
    );
    let target_key = world.get_by_dw_id(5002).expect("target re-spawned");
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x10)),
        "custom result 4 with target doing Death must return 0x10"
    );
    // Restore standing target for the remaining rows.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 0, 0, [0; 5], 0, 222),
        4,
    );
    let target_key = world.get_by_dw_id(5002).expect("target restored");
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 3. Change the packet-owned input: viewer custom 111 -> 333.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 333),
        5,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer changed");
    assert_eq!(
        world.get(viewer_key).expect("viewer entity").custom_camp,
        Some(333)
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "changed pair (333,222) is absent and must not reuse the old 0x4"
    );

    // Second producer (`VA 0x004ed4e0` semantics): resolve by dw_id and store
    // packet DWORD +0x5 (here 444) to +0xb0, including observed zero.
    assert!(world.set_custom_camp_by_dw_id(5002, 444));
    assert_eq!(
        world.get(target_key).expect("target entity").custom_camp,
        Some(444)
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "pair (333,444) is absent and must stay unknown"
    );
    assert!(!world.set_custom_camp_by_dw_id(9999, 444));

    // Restore (111,222)=4 context for mutation coverage, then exercise the
    // signed mutation semantics through the authoritative owner.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 111),
        6,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer restored");
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 0, 0, [0; 5], 0, 222),
        7,
    );
    let target_key = world.get_by_dw_id(5002).expect("target restored");
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    // Overwrite existing with zero (nonnegative overwrites).
    world.update_custom_camp_entry(111, 222, 0);
    assert_eq!(world.custom_camp_table().query(111, 222), 0);
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "custom result 0 continues to Task-35 routing"
    );
    // Restore 4, then route 8 into conditional peace (Task 36 owns it).
    world.update_custom_camp_entry(111, 222, 4);
    world.update_custom_camp_entry(111, 222, 8);
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "custom result 8 must enter Task-36 peace, not a numeric word"
    );
    // Signed negative deletes the existing entry; absent pair queries as 1.
    world.update_custom_camp_entry(111, 222, -1);
    assert_eq!(world.custom_camp_table().query(111, 222), 1);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ),);
    // Absent entry + zero/negative does nothing; + positive inserts.
    world.update_custom_camp_entry(111, 222, 0);
    world.update_custom_camp_entry(111, 222, -5);
    assert_eq!(world.custom_camp_table().query(111, 222), 1);
    world.update_custom_camp_entry(111, 222, 4);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 4. Reset: remote 0x29 removal drops the per-entity field with the entity.
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 5001 }),
        8,
    );
    assert!(world.get_by_dw_id(5001).is_none());
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "removed viewer key is stale and must stay unknown"
    );
    // The recycled slot starts from the construction default Some(0); the new 0x24 then supplies Some(aux_c7).
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 111),
        9,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer re-spawned");
    assert_eq!(
        world.get(viewer_key).expect("viewer entity").custom_camp,
        Some(111),
        "a new 0x24 supplies Some(aux_c7) again"
    );

    // 5. current_camp never replaces camp: Player viewer camp 1 (current 1)
    // vs Player target camp 0 (current 0), with current_camp values swapped to
    // prove the evaluator reads camp. Direct entities keep custom None so the
    // camp-zero gates decide before the custom lookup.
    let mut camp_viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0xC001);
    camp_viewer.camp = 1;
    camp_viewer.current_camp = 0;
    camp_viewer.custom_camp = None;
    let mut camp_target = test_entity(NpcKind::Player, NpcDoing::Stand, 0xC002);
    camp_target.camp = 0;
    camp_target.current_camp = 1;
    camp_target.custom_camp = None;
    assert_eq!(
        evaluate_verified_prefix(Some(&camp_viewer), Some(&camp_target), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "Player camp 1 vs camp 0 must return 0x4 even when current_camp is swapped"
    );

    // Missing custom input is not an absent pair: direct entities with None
    // stay unknown even though the shared table has no entry either.
    // Kind 0 (CombatNpc) avoids pet/master substitution so the custom gate
    // itself decides.
    let mut missing_viewer = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC003);
    missing_viewer.camp = 1;
    missing_viewer.custom_camp = None;
    let mut missing_target = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC004);
    missing_target.camp = 5;
    missing_target.custom_camp = Some(222);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&missing_viewer), Some(&missing_target), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "None custom input must not be treated as zero or an absent pair"
    );

    // Zero sentinel: Some(0) in either side queries as literal 1, then
    // continues routing (here Task-35 continuation for kind-0 vs kind-0).
    let mut zero_viewer = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC005);
    zero_viewer.camp = 1;
    zero_viewer.custom_camp = Some(0);
    let mut zero_target = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC006);
    zero_target.camp = 5;
    zero_target.custom_camp = Some(222);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&zero_viewer), Some(&zero_target), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "zero custom key queries as 1 and continues routing"
    );

    // Remaining kind routes: target kind 12 reaches the kind-6 gate only for
    // a resolved player viewer (VA 0x00493a48..0x00493a86 -> 0x00493fcb; see
    // the 2026-11-14 addendum in docs/evidence/custom-camp-relation-routing.md).
    // Viewer kind 0 avoids substitution but continues to the Task-35 tail.
    let mut kind12_target = test_entity(NpcKind::Other(12), NpcDoing::Stand, 0xC007);
    kind12_target.camp = 5;
    kind12_target.custom_camp = Some(222);
    let mut kind12_viewer = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC008);
    kind12_viewer.camp = 1;
    kind12_viewer.custom_camp = Some(111);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&kind12_viewer), Some(&kind12_target), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "non-player viewer with kind-12 target must continue to Task-35 tail, not 0x40"
    );
    kind12_target.doing = NpcDoing::Death;
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&kind12_viewer), Some(&kind12_target), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "defeated kind-12 target with non-player viewer must continue to Task-35 tail, not 0x10"
    );

    // Player viewer vs kind 0..=4 enters conditional peace (Task 36 owns it).
    // Target kind 0 avoids kind-4 linked substitution so the peace entry
    // itself decides.
    let mut peace_viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0xC009);
    peace_viewer.camp = 1;
    peace_viewer.custom_camp = Some(111);
    let mut peace_target = test_entity(NpcKind::CombatNpc, NpcDoing::Stand, 0xC00A);
    peace_target.camp = 5;
    peace_target.custom_camp = Some(222);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&peace_viewer), Some(&peace_target), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "Player vs kind-0 route enters Task-36 peace"
    );

    // Invalid/out-of-range kinds never clamp into a valid custom route.
    let mut invalid_viewer = test_entity(NpcKind::Unknown, NpcDoing::Stand, 0xC00B);
    invalid_viewer.custom_camp = Some(111);
    let mut invalid_target = test_entity(NpcKind::Other(255), NpcDoing::Stand, 0xC00C);
    invalid_target.custom_camp = Some(222);
    assert!(
        matches!(
            evaluate_verified_prefix(Some(&invalid_viewer), Some(&invalid_target), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "invalid kinds must stay unknown"
    );

    // Task-35 precedence: with a local controller present, unmodeled team/flag
    // predicates could override, so even a proven (111,222)=4 pair stays
    // unknown instead of skipping those predicates.
    world.update_custom_camp_entry(111, 222, 4);
    let local_key = world.get_by_dw_id(5002).expect("local candidate");
    assert!(world.set_local_player(local_key));
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "local controller present must block numeric custom conclusions"
    );
}

#[test]
fn custom_camp_packets_reach_relation() {
    use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
    use jx2_protocol::npc::{
        S2cCustomCampPairSync, S2cNpcCustomCampSync, S2cNpcRemoveSync, S2cSyncWorld,
    };
    use jx2_protocol::{EncodePacket, PacketWriter};
    use jx2_world::{NpcTemplateTable, RelationRaw, WorldState, WorldSyncHandler};

    fn decode_wire<P: EncodePacket>(
        dispatcher: &mut ProtocolDispatcher,
        packet: &P,
    ) -> ServerPacket {
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer).expect("encode S2C packet");
        dispatcher
            .decode_s2c(writer.as_slice())
            .expect("decode S2C packet")
    }

    let ctx = RelationContext::without_peace();
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();

    let sync_world = decode_wire(
        &mut dispatcher,
        &S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
    );
    sync.handle_packet(&mut world, &sync_world, 0);

    // 1. Send 0x88 before either entity exists to rule out an entity-existence guard.
    let pre_insert = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 711,
            key2: 722,
            value: 4,
        },
    );
    sync.handle_packet(&mut world, &pre_insert, 1);

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5003, 0, 1, 0, 0, [0; 5], 0, 711),
        2,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5004, 0, 5, 0, 0, [0; 5], 0, 722),
        3,
    );
    let pre_viewer = world.get_by_dw_id(5003).expect("pre_viewer spawned");
    let pre_target = world.get_by_dw_id(5004).expect("pre_target spawned");
    assert_eq!(
        world.evaluate_relation(Some(pre_viewer), Some(pre_target), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "0x88 sent before entity spawn must still take effect"
    );

    // Primary fixture pair: absent before 0x88, then asymmetric insert (111,222)=4.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5001, 0, 1, 0, 0, [0; 5], 0, 111),
        4,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5002, 0, 5, 0, 0, [0; 5], 0, 222),
        5,
    );
    let viewer_key = world.get_by_dw_id(5001).expect("viewer spawned");
    let target_key = world.get_by_dw_id(5002).expect("target spawned");
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "without 0x88 insert, forward relation must stay unknown"
    );

    let insert_111_222 = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: 4,
        },
    );
    sync.handle_packet(&mut world, &insert_111_222, 6);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(target_key), Some(viewer_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "reverse pair (222,111) must remain absent/unknown"
    );

    // 2. Signed 0x88 mutations: 0 -> 4 -> 8 -> -1 -> absent 0/-5 -> restore 4.
    let overwrite_zero = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: 0,
        },
    );
    sync.handle_packet(&mut world, &overwrite_zero, 7);
    assert_eq!(world.custom_camp_table().query(111, 222), 0);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    sync.handle_packet(&mut world, &insert_111_222, 8);
    assert_eq!(world.custom_camp_table().query(111, 222), 4);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    let overwrite_eight = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: 8,
        },
    );
    sync.handle_packet(&mut world, &overwrite_eight, 9);
    assert_eq!(world.custom_camp_table().query(111, 222), 8);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let delete_neg = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: -1,
        },
    );
    sync.handle_packet(&mut world, &delete_neg, 10);
    assert_eq!(world.custom_camp_table().query(111, 222), 1);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let absent_neg = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: -5,
        },
    );
    sync.handle_packet(&mut world, &overwrite_zero, 11);
    sync.handle_packet(&mut world, &absent_neg, 12);
    assert_eq!(world.custom_camp_table().query(111, 222), 1);

    sync.handle_packet(&mut world, &insert_111_222, 13);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 3. 0x89 changes target custom key 222 -> 333 -> 222 without altering camp/current_camp.
    let target_to_333 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5002,
            custom_camp: 333,
        },
    );
    sync.handle_packet(&mut world, &target_to_333, 14);
    assert!(matches!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    let target_entity = world.get(target_key).expect("target entity");
    assert_eq!(target_entity.camp, 5);
    assert_eq!(target_entity.current_camp, 5);
    assert!(matches!(
        world.evaluate_relation(Some(target_key), Some(viewer_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    let target_to_222 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5002,
            custom_camp: 222,
        },
    );
    sync.handle_packet(&mut world, &target_to_222, 15);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 4. 0x89 stores observed zero (kind-0 target and standing kind-12 target).
    let target_to_zero = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5002,
            custom_camp: 0,
        },
    );
    sync.handle_packet(&mut world, &target_to_zero, 16);
    assert_eq!(
        world.get(target_key).expect("target entity").custom_camp,
        Some(0)
    );
    sync.handle_packet(&mut world, &target_to_222, 17);

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(5005, 12, 5, 0, 0, [0; 5], 0, 222),
        18,
    );
    let kind12_key = world.get_by_dw_id(5005).expect("kind-12 target spawned");
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(kind12_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    let kind12_to_zero = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5005,
            custom_camp: 0,
        },
    );
    sync.handle_packet(&mut world, &kind12_to_zero, 19);
    assert_eq!(
        world.get(kind12_key).expect("kind-12 entity").custom_camp,
        Some(0)
    );
    // The kind-0 viewer never reaches the player-only kind-12 gate
    // (VA 0x00493a48..0x00493a86; evidence addendum 2026-11-14): the
    // zero-key lookup continues to the Task-35 tail.
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(kind12_key), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "standing kind-12 target with custom 0 and non-player viewer must continue to Task-35 tail, not 0x40"
    );

    // 5. Unknown ID and removed/stale ID leave entities and table untouched.
    let count_before = world.entity_count();
    let unknown_id_sync = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 9999,
            custom_camp: 444,
        },
    );
    sync.handle_packet(&mut world, &unknown_id_sync, 20);
    assert_eq!(world.entity_count(), count_before);
    assert!(world.get_by_dw_id(9999).is_none());
    assert_eq!(world.custom_camp_table().query(111, 222), 4);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    let remove_kind12 = decode_wire(&mut dispatcher, &S2cNpcRemoveSync { id: 5005 });
    sync.handle_packet(&mut world, &remove_kind12, 21);
    assert!(world.get_by_dw_id(5005).is_none());
    let stale_id_sync = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5005,
            custom_camp: 777,
        },
    );
    sync.handle_packet(&mut world, &stale_id_sync, 22);
    assert!(world.get_by_dw_id(5005).is_none());
    assert!(world.get(kind12_key).is_none());
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 6. Local player ID: 0x89 writes value including zero without local-player exclusion;
    // Task-35 local-controller precedence still gates evaluate_relation.
    assert!(world.set_local_player(viewer_key));
    let local_to_555 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5001,
            custom_camp: 555,
        },
    );
    sync.handle_packet(&mut world, &local_to_555, 23);
    assert_eq!(
        world.get(viewer_key).expect("local viewer").custom_camp,
        Some(555)
    );
    let local_to_zero = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5001,
            custom_camp: 0,
        },
    );
    sync.handle_packet(&mut world, &local_to_zero, 24);
    assert_eq!(
        world.get(viewer_key).expect("local viewer").custom_camp,
        Some(0)
    );
    let local_to_111 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 5001,
            custom_camp: 111,
        },
    );
    sync.handle_packet(&mut world, &local_to_111, 25);
    assert_eq!(
        world.get(viewer_key).expect("local viewer").custom_camp,
        Some(111)
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "local controller present must keep Task-35 ConservativeUnknown precedence"
    );
}

#[test]
fn custom_camp_lifecycle_follows_binary() {
    use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
    use jx2_protocol::npc::{
        S2cCustomCampPairSync, S2cNpcCustomCampSync, S2cNpcMedSync, S2cNpcRemoveSync,
        S2cNpcSyncWithoutPos, S2cSyncWorld,
    };
    use jx2_protocol::{EncodePacket, PacketWriter};
    use jx2_world::{
        NpcTemplateTable, RelationRaw, SkillDef, WorldMpsCoord, WorldState, WorldSyncHandler,
    };

    fn decode_wire<P: EncodePacket>(
        dispatcher: &mut ProtocolDispatcher,
        packet: &P,
    ) -> ServerPacket {
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer).expect("encode S2C packet");
        dispatcher
            .decode_s2c(writer.as_slice())
            .expect("decode S2C packet")
    }

    let ctx = RelationContext::without_peace();
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.skills.insert(SkillDef {
        id: 1,
        skill_type: -1,
        max_level: 1,
        max_expand_level: 1,
    });
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();

    let sync_world_1 = decode_wire(
        &mut dispatcher,
        &S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
    );
    sync.handle_packet(&mut world, &sync_world_1, 0);

    // 1. NPC construction/reset proves zero at VA 0x0048eec5 for both fresh paths.
    let fresh_0x40 = decode_wire(
        &mut dispatcher,
        &S2cNpcSyncWithoutPos {
            id: 6101,
            npc_setting_idx: (4 << 16) | 3,
            mps_x: 4096,
            mps_y: 1024,
            life_percent: 90,
            duration_s: 3,
            state_raw: [0; 8],
        },
    );
    sync.handle_packet(&mut world, &fresh_0x40, 1);
    let key_0x40 = world.get_by_dw_id(6101).expect("0x40 entity spawned");
    assert_eq!(
        world.get(key_0x40).expect("0x40 entity").custom_camp,
        Some(0)
    );

    let fresh_0x7e = decode_wire(
        &mut dispatcher,
        &S2cNpcMedSync {
            id: 6102,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 55,
            dir: 12,
            related_id: 0,
            word_param: 1,
            byte_param1: 1,
            byte_param2: 0,
        },
    );
    sync.handle_packet(&mut world, &fresh_0x7e, 2);
    let key_0x7e = world.get_by_dw_id(6102).expect("0x7e entity spawned");
    assert_eq!(
        world.get(key_0x7e).expect("0x7e entity").custom_camp,
        Some(0)
    );

    // 2. Pair (111,222)=4 via 0x88; hydrate viewer (kind 0) and target (standing kind 12).
    let pair_111_222 = decode_wire(
        &mut dispatcher,
        &S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: 4,
        },
    );
    sync.handle_packet(&mut world, &pair_111_222, 3);

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6001, 0, 1, 0, 0, [0; 5], 0, 111),
        4,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6002, 12, 5, 0, 0, [0; 5], 0, 0),
        5,
    );
    let viewer_key = world.get_by_dw_id(6001).expect("viewer spawned");
    let target_key = world.get_by_dw_id(6002).expect("target spawned");

    // Kind-4 target owner resolution precedes custom input (VA 0x00493822..0x00493883).
    // This assertion verifies the owner gate; custom-input coverage needs a separate controlled route.
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(key_0x40), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason
                    == "beyond verified prefix; camp/master/party/battlefield need downstream scope"
        ),
        "fresh 0x40 without owner must stay unknown at the owner gate, not the custom-input gate"
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(key_0x7e), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1)),
        "fresh kind-14 target takes its established kind exit for a kind-0 viewer"
    );

    let set_target_222 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 6002,
            custom_camp: 222,
        },
    );
    sync.handle_packet(&mut world, &set_target_222, 6);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // Packet-backed owner gate control: a Player owner with known custom 222
    // lets a fresh kind-4 (own field zero) resolve to raw 0x4 through the
    // existing (111, 222) = 4 pair. The 0x40 linked identity is create-only
    // from state_raw (Task 38), and the Player 0x24 owner list only back-patches
    // kind-13 master slots (Task 40), so the kind-4 must be spawned after its
    // owner exists with state_raw naming that owner.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6201, 5, 1, 0, 0, [0; 5], 0, 222),
        61,
    );
    let owner_key = world.get_by_dw_id(6201).expect("player owner spawned");
    assert_eq!(
        world.get(owner_key).expect("owner entity").custom_camp,
        Some(222)
    );
    let mut linked_state_raw = [0u8; 8];
    linked_state_raw[..4].copy_from_slice(&6201u32.to_le_bytes());
    let linked_0x40 = decode_wire(
        &mut dispatcher,
        &S2cNpcSyncWithoutPos {
            id: 6103,
            npc_setting_idx: (4 << 16) | 3,
            mps_x: 4096,
            mps_y: 1024,
            life_percent: 90,
            duration_s: 3,
            state_raw: linked_state_raw,
        },
    );
    sync.handle_packet(&mut world, &linked_0x40, 62);
    let key_linked_0x40 = world.get_by_dw_id(6103).expect("linked 0x40 spawned");
    assert_eq!(
        world
            .get(key_linked_0x40)
            .expect("linked 0x40 entity")
            .custom_camp,
        Some(0)
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(key_linked_0x40), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "owner resolution must precede custom input: zero-input kind-4 reaches raw 0x4 via its owner"
    );
    // Missing-owner counter-control: the same fresh shape without a live owner
    // cannot reach raw 0x4.
    let mut missing_state_raw = [0u8; 8];
    missing_state_raw[..4].copy_from_slice(&9999u32.to_le_bytes());
    let missing_0x40 = decode_wire(
        &mut dispatcher,
        &S2cNpcSyncWithoutPos {
            id: 6104,
            npc_setting_idx: (4 << 16) | 3,
            mps_x: 4096,
            mps_y: 1024,
            life_percent: 90,
            duration_s: 3,
            state_raw: missing_state_raw,
        },
    );
    sync.handle_packet(&mut world, &missing_0x40, 63);
    let key_missing_0x40 = world
        .get_by_dw_id(6104)
        .expect("missing-owner 0x40 spawned");
    assert_eq!(
        world
            .get(key_missing_0x40)
            .expect("missing-owner 0x40 entity")
            .custom_camp,
        Some(0)
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(key_missing_0x40), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "kind-4 without a live owner must stay unknown and cannot prove custom-input behavior"
    );

    // Existing-entity 0x40 and 0x7e updates preserve observed custom_camp and raw 0x4.
    let update_0x40 = decode_wire(
        &mut dispatcher,
        &S2cNpcSyncWithoutPos {
            id: 6002,
            npc_setting_idx: 0,
            mps_x: 100,
            mps_y: 100,
            life_percent: 75,
            duration_s: 2,
            state_raw: [0; 8],
        },
    );
    sync.handle_packet(&mut world, &update_0x40, 7);
    // Assert applied packet effects and preserved custom input after each update.
    // The 0x40 duration store is observed at VA 0x004e5629.
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x40")
            .life_percent,
        75
    );
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x40")
            .duration_ticks,
        36
    );
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x40")
            .custom_camp,
        Some(222)
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    let update_0x7e = decode_wire(
        &mut dispatcher,
        &S2cNpcMedSync {
            id: 6002,
            mps_x: 3000,
            mps_y: 2000,
            life_percent: 65,
            dir: 15,
            related_id: 0,
            word_param: 1,
            byte_param1: 1,
            byte_param2: 0,
        },
    );
    sync.handle_packet(&mut world, &update_0x7e, 8);
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x7e")
            .life_percent,
        65
    );
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x7e")
            .mps_pos(),
        WorldMpsCoord::new_2d(3000, 2000)
    );
    assert_eq!(
        world.get(target_key).expect("target entity after 0x7e").dir,
        15
    );
    assert_eq!(
        world
            .get(target_key)
            .expect("target entity after 0x7e")
            .custom_camp,
        Some(222)
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 3. Observed zero control on standing kind-12 target -> Some(0), lookup 1.
    // The kind-0 viewer never reaches the player-only kind-12 gate
    // (VA 0x00493a48..0x00493a86; evidence addendum 2026-11-14), so the
    // zero-key lookup continues to the Task-35 tail.
    let set_target_zero = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: 6002,
            custom_camp: 0,
        },
    );
    sync.handle_packet(&mut world, &set_target_zero, 9);
    assert_eq!(
        world.get(target_key).expect("target entity").custom_camp,
        Some(0)
    );
    assert_eq!(world.custom_camp_table().query(111, 0), 1);
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "zero-key kind-12 target with non-player viewer must continue to Task-35 tail, not 0x40"
    );

    // 4. Remote 0x29 removal and fresh generation retain shared pair entry.
    sync.handle_packet(&mut world, &set_target_222, 10);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );
    let remove_target = decode_wire(&mut dispatcher, &S2cNpcRemoveSync { id: 6002 });
    sync.handle_packet(&mut world, &remove_target, 11);
    assert!(world.get(target_key).is_none());
    assert!(world.get_by_dw_id(6002).is_none());

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6002, 12, 5, 0, 0, [0; 5], 0, 333),
        12,
    );
    let respawned_key = world.get_by_dw_id(6002).expect("respawned target");
    assert_ne!(respawned_key, target_key);
    assert!(world.get(target_key).is_none());
    // Absent (111,333) pair with the kind-0 viewer continues to the Task-35
    // tail: the kind-12 gate requires a resolved player viewer
    // (evidence addendum 2026-11-14).
    assert!(
        matches!(
            world.evaluate_relation(Some(viewer_key), Some(respawned_key), &ctx),
            RelationOutcome::ConservativeUnknown { reason }
                if reason == "beyond Task-34 scope; Task-11-06-35 owns continuation"
        ),
        "absent-pair kind-12 target with non-player viewer must continue to Task-35 tail, not 0x40"
    );

    sync.handle_packet(&mut world, &set_target_222, 13);
    assert_eq!(
        world.evaluate_relation(Some(viewer_key), Some(respawned_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 5. 0x22 world transition drops entities while conservative policy retains shared table.
    let sync_world_2 = decode_wire(
        &mut dispatcher,
        &S2cSyncWorld {
            subworld_id: 2,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
    );
    sync.handle_packet(&mut world, &sync_world_2, 14);
    assert_eq!(world.entity_count(), 0);
    assert!(world.get(viewer_key).is_none());
    assert!(world.get(respawned_key).is_none());

    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6001, 0, 1, 0, 0, [0; 5], 0, 111),
        15,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6002, 12, 5, 0, 0, [0; 5], 0, 222),
        16,
    );
    let viewer_2 = world.get_by_dw_id(6001).expect("viewer recreated");
    let target_2 = world.get_by_dw_id(6002).expect("target recreated");
    assert_eq!(
        world.evaluate_relation(Some(viewer_2), Some(target_2), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
    );

    // 6. Death/doing and local 0x29 do not reset custom_camp.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(6002, 12, 5, 5, 0, [0; 5], 0, 222),
        17,
    );
    assert_eq!(
        world.get(target_2).expect("doing=5 target").custom_camp,
        Some(222)
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer_2), Some(target_2), &ctx),
        RelationOutcome::Raw(RelationRaw(0x10)),
    );

    assert!(world.set_local_player(viewer_2));
    let remove_local = decode_wire(&mut dispatcher, &S2cNpcRemoveSync { id: 6001 });
    sync.handle_packet(&mut world, &remove_local, 18);
    assert_eq!(
        world
            .get(viewer_2)
            .expect("local viewer preserved")
            .custom_camp,
        Some(111)
    );

    // Released NPC slots are reset before reuse (0x00494682 -> 0x0048eec5).
    // Exercise both writer-free spawn paths through the real packet seam.
    let mut tick = 19;
    for (id, spawn_packet) in [(6101, &fresh_0x40), (6102, &fresh_0x7e)] {
        sync.handle_packet(&mut world, spawn_packet, tick);
        tick += 1;
        let old_key = world.get_by_dw_id(id).expect("fresh recycling probe");
        assert_eq!(world.get(old_key).unwrap().custom_camp, Some(0));

        let hydrate = decode_wire(
            &mut dispatcher,
            &S2cNpcCustomCampSync {
                id,
                custom_camp: 777,
            },
        );
        sync.handle_packet(&mut world, &hydrate, tick);
        tick += 1;
        assert_eq!(world.get(old_key).unwrap().custom_camp, Some(777));

        let remove = decode_wire(&mut dispatcher, &S2cNpcRemoveSync { id });
        sync.handle_packet(&mut world, &remove, tick);
        tick += 1;
        assert!(world.get(old_key).is_none());
        assert!(world.get_by_dw_id(id).is_none());

        sync.handle_packet(&mut world, spawn_packet, tick);
        tick += 1;
        let new_key = world.get_by_dw_id(id).expect("recreated recycling probe");
        assert_ne!(new_key, old_key);
        assert_eq!(world.get(new_key).unwrap().custom_camp, Some(0));
    }
}

#[test]
fn custom_camp_kind12_requires_player_viewer() {
    use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
    use jx2_protocol::npc::S2cSyncWorld;
    use jx2_world::{NpcTemplateTable, RelationRaw, WorldState, WorldSyncHandler};

    const TASK35_TAIL: &str = "beyond Task-34 scope; Task-11-06-35 owns continuation";
    const TASK36_PEACE: &str = "conditional peace block owned by Task-11-06-36";

    fn apply_0x88(
        sync: &mut WorldSyncHandler,
        world: &mut WorldState,
        dispatcher: &mut ProtocolDispatcher,
        key1: u32,
        key2: u32,
        value: i32,
        tick: u64,
    ) {
        let mut bytes = Vec::with_capacity(13);
        bytes.push(0x88);
        bytes.extend_from_slice(&key1.to_le_bytes());
        bytes.extend_from_slice(&key2.to_le_bytes());
        bytes.extend_from_slice(&value.to_le_bytes());
        let packet: ServerPacket = dispatcher
            .decode_s2c(&bytes)
            .expect("literal 0x88 frame must decode");
        sync.handle_packet(world, &packet, tick);
    }

    let ctx = RelationContext::without_peace();
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();
    let mut tick = 0u64;

    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        tick,
    );
    tick += 1;

    // Distinct standing viewers with raw kinds 0/5/12 and one kind-12 target.
    // All customs are known nonzero; no ordered pair is inserted yet. The
    // player viewer keeps a nonzero camp.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(7001, 0, 1, 0, 0, [0; 5], 0, 111),
        tick,
    );
    tick += 1;
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(7002, 5, 1, 0, 0, [0; 5], 0, 111),
        tick,
    );
    tick += 1;
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(7003, 12, 1, 0, 0, [0; 5], 0, 111),
        tick,
    );
    tick += 1;
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(7004, 12, 5, 0, 0, [0; 5], 0, 222),
        tick,
    );
    tick += 1;

    let viewer0_key = world.get_by_dw_id(7001).expect("kind-0 viewer spawned");
    let viewer5_key = world.get_by_dw_id(7002).expect("player viewer spawned");
    let viewer12_key = world.get_by_dw_id(7003).expect("kind-12 viewer spawned");
    let target_key = world.get_by_dw_id(7004).expect("kind-12 target spawned");
    assert_eq!(
        world.get(viewer0_key).expect("kind-0 viewer").custom_camp,
        Some(111)
    );
    assert_eq!(
        world.get(viewer5_key).expect("player viewer").custom_camp,
        Some(111)
    );
    assert_eq!(
        world.get(viewer5_key).expect("player viewer").camp,
        1,
        "player viewer keeps a nonzero camp"
    );
    assert_eq!(
        world.get(viewer12_key).expect("kind-12 viewer").custom_camp,
        Some(111)
    );
    assert_eq!(
        world.get(target_key).expect("kind-12 target").custom_camp,
        Some(222)
    );
    assert_eq!(world.custom_camp_table().query(111, 222), 1);
    // Set standing explicitly: the spawn state_byte encoding is not used to
    // infer doing states in this focused evaluator control.
    for key in [viewer0_key, viewer5_key, viewer12_key, target_key] {
        world.get_mut(key).expect("spawned entity").doing = NpcDoing::Stand;
    }

    // Absent pair (lookup 1): only the player viewer reaches the kind-12 gate.
    for doing in [NpcDoing::Stand, NpcDoing::Death, NpcDoing::Corpse] {
        world.get_mut(target_key).expect("target").doing = doing;
        let expected_player = match doing {
            NpcDoing::Stand => RelationOutcome::Raw(RelationRaw(0x40)),
            _ => RelationOutcome::Raw(RelationRaw(0x10)),
        };
        assert_eq!(
            world.evaluate_relation(Some(viewer5_key), Some(target_key), &ctx),
            expected_player,
            "absent pair: player viewer with target doing {doing:?} must reach the kind-12 gate"
        );
        for (viewer_key, raw_kind) in [(viewer0_key, 0), (viewer12_key, 12)] {
            assert!(
                matches!(
                    world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
                    RelationOutcome::ConservativeUnknown { reason }
                        if reason == TASK35_TAIL
                ),
                "absent pair: viewer kind {raw_kind} with target doing {doing:?} must continue to Task-35 tail"
            );
        }
    }

    // Pair result 4 keeps its earlier precedence for every viewer kind, so it
    // must not move behind the kind gate.
    apply_0x88(&mut sync, &mut world, &mut dispatcher, 111, 222, 4, tick);
    tick += 1;
    assert_eq!(world.custom_camp_table().query(111, 222), 4);
    for doing in [NpcDoing::Stand, NpcDoing::Death, NpcDoing::Corpse] {
        world.get_mut(target_key).expect("target").doing = doing;
        let expected = match doing {
            NpcDoing::Stand => RelationOutcome::Raw(RelationRaw(0x4)),
            _ => RelationOutcome::Raw(RelationRaw(0x10)),
        };
        for (viewer_key, raw_kind) in [(viewer0_key, 0), (viewer5_key, 5), (viewer12_key, 12)] {
            assert_eq!(
                world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
                expected,
                "pair result 4: viewer kind {raw_kind} with target doing {doing:?} must stay before the kind gate"
            );
        }
    }

    // Pair result 8 enters conditional peace (Task-36) for every viewer kind.
    apply_0x88(&mut sync, &mut world, &mut dispatcher, 111, 222, 8, tick);
    assert_eq!(world.custom_camp_table().query(111, 222), 8);
    for doing in [NpcDoing::Stand, NpcDoing::Death, NpcDoing::Corpse] {
        world.get_mut(target_key).expect("target").doing = doing;
        for (viewer_key, raw_kind) in [(viewer0_key, 0), (viewer5_key, 5), (viewer12_key, 12)] {
            assert!(
                matches!(
                    world.evaluate_relation(Some(viewer_key), Some(target_key), &ctx),
                    RelationOutcome::ConservativeUnknown { reason }
                        if reason == TASK36_PEACE
                ),
                "pair result 8: viewer kind {raw_kind} with target doing {doing:?} must enter Task-36 peace"
            );
        }
    }
}
