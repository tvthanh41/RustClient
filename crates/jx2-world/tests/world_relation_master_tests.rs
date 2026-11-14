//! Master/owner relation seam tests (TASK-11-06-33): identity resolution,
//! late binding, and owner backpatch. Shared fixtures: `relation_common`.
//! Binary provenance: see the header of `world_relation_tests.rs`.

#[allow(dead_code)]
mod relation_common;

use jx2_world::{NpcDoing, RelationContext, RelationOutcome, RelationRaw};

use relation_common::{decode_0x40_packet, npc_normal_packet, state_raw_with_owner};

/// TASK-11-06-33: world/protocol-to-relation seam test covering valid master,
/// missing master, removed/reused identity, both resolution sides, repeated
/// post-substitution gates, and the preserved non-player-to-Pet early gate.
#[test]
fn relation_master_resolution_preserves_identity_and_precedence() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{NpcTemplateTable, WorldState, WorldSyncHandler};

    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let ctx = RelationContext::without_peace();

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

    // 1. Spawn kind 13 pet BEFORE its master (missing master -> ConservativeUnknown).
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2002, 13, 1, 0, 0, [0; 5], 1001),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 1, 0, 0, [0; 5], 0),
        2,
    );
    let pet13_key = world.get_by_dw_id(2002).expect("kind 13 spawned");
    let other_player_key = world.get_by_dw_id(1002).expect("other player spawned");
    assert!(
        matches!(
            world.evaluate_relation(Some(pet13_key), Some(other_player_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "kind 13 with missing master must stay ConservativeUnknown"
    );

    // 2. Spawn owner Player with linked_npc_ids[0] = 2002 (back-patches kind 13 master.key).
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
        3,
    );
    let owner_key = world.get_by_dw_id(1001).expect("owner spawned");
    assert_eq!(
        world.evaluate_relation(Some(pet13_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000)),
        "kind 13 viewing its own Player master must return 0x80000"
    );
    assert_eq!(
        world.evaluate_relation(Some(other_player_key), Some(pet13_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x2000)),
        "Player viewing kind 13 target must return 0x2000"
    );

    // 3. kind 13 with 0x4000_0000 flag routes Player/owner/monster to ConservativeUnknown.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2004, 13, 1, 0, 1, [0; 5], 1001),
        4,
    );
    let flagged13_key = world.get_by_dw_id(2004).expect("flagged kind 13 spawned");
    assert!(
        matches!(
            world.evaluate_relation(Some(flagged13_key), Some(owner_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "flagged kind 13 viewing owner must route to ConservativeUnknown"
    );

    // 4. Spawn kind 7 Pet owned by 1001 via 0x24.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2001, 7, 1, 0, 0, [0; 5], 1001),
        5,
    );
    let pet7_key = world.get_by_dw_id(2001).expect("kind 7 spawned");
    assert_eq!(
        world.evaluate_relation(Some(owner_key), Some(pet7_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x20000)),
        "Player owner vs Pet target must return 0x20000"
    );
    assert_eq!(
        world.evaluate_relation(Some(other_player_key), Some(pet7_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1)),
        "Non-owner Player vs Pet target must return 0x1"
    );
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000)),
        "Pet viewer vs Player owner must return 0x80000"
    );

    // 5. Preserved non-player-to-Pet early gate (`kind 0` -> `Pet`) and `kind 0` -> `kind 13`.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(3001, 0, 1, 0, 0, [0; 5], 0),
        6,
    );
    let monster_key = world.get_by_dw_id(3001).expect("monster spawned");
    assert_eq!(
        world.evaluate_relation(Some(monster_key), Some(pet7_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1)),
        "Non-player Monster -> Pet must preserve early 0x1 gate"
    );
    assert_eq!(
        world.evaluate_relation(Some(monster_key), Some(pet13_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "Non-player Monster -> kind 13 must return 0x8"
    );

    // 6. Post-substitution gates: camp-zero Player, Dialoger (kind 6), self, and doing 5.
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1003, 5, 0, 0, 0, [0; 5], 0),
        7,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(4001, 6, 1, 0, 0, [0; 5], 0),
        8,
    );
    let camp0_player_key = world.get_by_dw_id(1003).expect("camp 0 player spawned");
    let dialoger_key = world.get_by_dw_id(4001).expect("dialoger spawned");
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(camp0_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4)),
        "Pet -> camp 0 Player substitutes Pet to owner (camp 1) and returns 0x4"
    );
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(dialoger_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40)),
        "Pet -> Dialoger reaches post-substitution kind-6 gate and returns 0x40"
    );

    // Kind-4 viewer and target substitution driven by 0x40 (`+0x11` linked ID).
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3002,
            (4 << 16) | 1,
            (100 * 32, 100 * 32),
            100,
            5,
            state_raw_with_owner(1001, [0; 4]),
        ),
        9,
    );
    let linked4_key = world.get_by_dw_id(3002).expect("linked kind 4 spawned");
    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000)),
        "kind-4 viewer viewing its Player owner must return 0x80000"
    );
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(linked4_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x2)),
        "Pet and kind 4 sharing owner must hit post-substitution self (0x2)"
    );

    // Post-substitution viewer doing 5 (`Death`) -> `0x1`.
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(other_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1)),
        "Pet with Death-state master must hit post-substitution doing 5/6 gate (0x1)"
    );
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Stand;

    // 7. Removed & reused dw_id must stay ConservativeUnknown (never resolve to replacement).
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
        10,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        11,
    );
    let replacement_key = world.get_by_dw_id(1001).expect("replacement spawned");
    assert_ne!(
        replacement_key, owner_key,
        "SlotMap key generation must differ"
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(pet7_key), Some(replacement_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "Pet viewing reused dw_id after master removal must stay ConservativeUnknown"
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(replacement_key), Some(pet7_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "Replacement Player viewing stale Pet must stay ConservativeUnknown"
    );
}

#[test]
fn relation_late_binding_rejects_reused_owner_generation() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{NpcTemplateTable, WorldState, WorldSyncHandler};

    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let ctx = RelationContext::without_peace();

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

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2002, 13, 1, 0, 0, [0; 5], 1001),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2003, 13, 1, 0, 0, [0; 5], 1002),
        2,
    );
    let pet13_listed_key = world.get_by_dw_id(2002).expect("kind 13 (2002) spawned");
    let pet13_unlisted_key = world.get_by_dw_id(2003).expect("kind 13 (2003) spawned");

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
        3,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 1, 0, 0, [2003, 0, 0, 0, 0], 0),
        4,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2001, 7, 1, 0, 0, [0; 5], 1001),
        5,
    );
    let owner1_key = world.get_by_dw_id(1001).expect("owner 1001 spawned");
    let owner2_key = world.get_by_dw_id(1002).expect("owner 1002 spawned");
    let pet7_key = world.get_by_dw_id(2001).expect("kind 7 spawned");

    assert_eq!(
        world.evaluate_relation(Some(pet13_listed_key), Some(owner1_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
    assert_eq!(
        world.evaluate_relation(Some(pet13_unlisted_key), Some(owner2_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
        6,
    );
    assert_eq!(
        world.evaluate_relation(Some(pet13_listed_key), Some(owner1_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );

    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
        7,
    );
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1002 }),
        8,
    );

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 2001, 0, 0, 0], 0),
        9,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 1, 0, 0, [0; 5], 0),
        10,
    );
    let replacement1_key = world.get_by_dw_id(1001).expect("replacement 1001 spawned");
    let replacement2_key = world.get_by_dw_id(1002).expect("replacement 1002 spawned");
    assert_ne!(replacement1_key, owner1_key);
    assert_ne!(replacement2_key, owner2_key);

    assert!(matches!(
        world.evaluate_relation(Some(pet13_listed_key), Some(replacement1_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        world.evaluate_relation(Some(pet13_unlisted_key), Some(replacement2_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        world.evaluate_relation(Some(pet7_key), Some(replacement1_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        world.evaluate_relation(Some(replacement1_key), Some(pet7_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2002, 13, 1, 0, 0, [0; 5], 1001),
        11,
    );
    assert_eq!(
        world.evaluate_relation(Some(pet13_listed_key), Some(replacement1_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
}
