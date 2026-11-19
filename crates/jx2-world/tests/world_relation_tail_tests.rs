//! Non-player relation tail coverage for Task-11-06-35.

#[allow(dead_code)]
mod relation_common;

use jx2_protocol::npc::{S2cCustomCampPairSync, S2cNpcCustomCampSync, S2cSyncWorld};
use jx2_protocol::{dispatcher::ServerPacket, EncodePacket, PacketWriter, ProtocolDispatcher};
use jx2_world::{
    EntityKey, NpcDoing, NpcTemplateTable, RelationContext, RelationOutcome, RelationRaw,
    WorldState, WorldSyncHandler, RELATION_RAW_KIND8_GATE_DEFAULT,
};
use relation_common::{decode_0x40_packet, npc_normal_packet_with_custom, state_raw_with_owner};

const PEACE_ENTRY: RelationOutcome = RelationOutcome::ConservativeUnknown {
    reason: "conditional peace entry owned by Task-11-06-36",
};

fn setup_world() -> (WorldState, WorldSyncHandler) {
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
    (world, sync)
}

fn spawn(
    world: &mut WorldState,
    sync: &mut WorldSyncHandler,
    id: u32,
    kind: u8,
    custom_camp: u32,
) -> EntityKey {
    let packet = npc_normal_packet_with_custom(id, kind, 1, 0, 0, [0; 5], 0, custom_camp);
    sync.handle_packet(world, &packet, 1);
    world
        .get_by_dw_id(id)
        .expect("NPC normal sync spawns entity")
}

#[test]
fn nonplayer_tail_gates_match_binary() {
    let (mut world, mut sync) = setup_world();
    let ctx = RelationContext::without_peace();
    let ordinary = RelationOutcome::Raw(RelationRaw(0x1));
    assert_eq!(RELATION_RAW_KIND8_GATE_DEFAULT, 0x100);
    let kind8 = RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND8_GATE_DEFAULT));
    let defeated = RelationOutcome::Raw(RelationRaw(0x10));

    // Social relation evidence claims 13-14 and matrix rows 14-18.
    let cases = [
        (0, 0, ordinary, defeated),
        (0, 8, PEACE_ENTRY, PEACE_ENTRY),
        (0, 12, PEACE_ENTRY, PEACE_ENTRY),
        (5, 8, kind8, defeated),
        (5, 9, ordinary, defeated),
        (8, 0, kind8, defeated),
        (8, 8, kind8, defeated),
        (9, 8, kind8, defeated),
        (9, 9, ordinary, defeated),
        (12, 0, PEACE_ENTRY, PEACE_ENTRY),
        (12, 8, ordinary, defeated),
        (12, 12, ordinary, defeated),
    ];
    assert_eq!(world.custom_camp_table().query(111, 222), 1);
    for (index, (viewer_kind, target_kind, standing, down)) in (0u32..).zip(cases) {
        let viewer = spawn(&mut world, &mut sync, 100 + 2 * index, viewer_kind, 111);
        let target = spawn(&mut world, &mut sync, 101 + 2 * index, target_kind, 222);
        for (doing, expected) in [
            (NpcDoing::Stand, standing),
            (NpcDoing::Death, down),
            (NpcDoing::Corpse, down),
        ] {
            world.get_mut(target).expect("target").doing = doing;
            assert_eq!(
                world.evaluate_relation(Some(viewer), Some(target), &ctx),
                expected,
                "viewer kind {viewer_kind}, target kind {target_kind}, target doing {doing:?}"
            );
        }
    }

    let owner_id = 201;
    spawn(&mut world, &mut sync, owner_id, 7, 111);
    let linked_packet = decode_0x40_packet(
        202,
        (4 << 16) | 1,
        (3200, 3200),
        100,
        0,
        state_raw_with_owner(owner_id, [0; 4]),
    );
    sync.handle_packet(&mut world, &linked_packet, 2);
    let linked_viewer = world.get_by_dw_id(202).expect("kind-4 viewer from 0x40");
    let target9 = spawn(&mut world, &mut sync, 203, 9, 222);
    let target0 = spawn(&mut world, &mut sync, 204, 0, 222);
    // Matrix row 14 uses the resolved kind 7 instead of the packet viewer's kind 4.
    assert_eq!(
        world.evaluate_relation(Some(linked_viewer), Some(target9), &ctx),
        ordinary
    );
    assert_eq!(
        world.evaluate_relation(Some(linked_viewer), Some(target0), &ctx),
        PEACE_ENTRY
    );
}

#[test]
fn social_relation_predicates_preserve_precedence() {
    fn decode_wire(packet: &impl EncodePacket) -> ServerPacket {
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer).expect("encode S2C packet");
        ProtocolDispatcher::new()
            .decode_s2c(writer.as_slice())
            .expect("decode S2C packet")
    }

    let (mut world, mut sync) = setup_world();
    let ctx = RelationContext::without_peace();
    let viewer5 = spawn(&mut world, &mut sync, 301, 5, 111);
    let target5 = spawn(&mut world, &mut sync, 302, 5, 222);
    let target12 = spawn(&mut world, &mut sync, 303, 12, 222);
    let viewer9 = spawn(&mut world, &mut sync, 304, 9, 111);
    let viewer8 = spawn(&mut world, &mut sync, 305, 8, 111);
    let target9_id = 306;
    let target9 = spawn(&mut world, &mut sync, target9_id, 9, 333);

    assert_eq!(
        world.evaluate_relation(Some(viewer5), Some(target5), &ctx),
        RelationOutcome::ConservativeUnknown {
            reason: "beyond Task-34 scope; Task-11-06-35 owns continuation",
        }
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer9), Some(target9), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    for (doing, raw) in [
        (NpcDoing::Stand, 0x40),
        (NpcDoing::Death, 0x10),
        (NpcDoing::Corpse, 0x10),
    ] {
        world.get_mut(target12).expect("kind-12 target").doing = doing;
        assert_eq!(
            world.evaluate_relation(Some(viewer5), Some(target12), &ctx),
            RelationOutcome::Raw(RelationRaw(raw)),
            "player-only kind-12 gate, target doing {doing:?}"
        );
    }

    let pair_packet = |value| {
        decode_wire(&S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value,
        })
    };
    sync.handle_packet(&mut world, &pair_packet(4), 2);
    assert_eq!(
        world.evaluate_relation(Some(viewer8), Some(target9), &ctx),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND8_GATE_DEFAULT)),
        "pair 111/222 must not affect target custom key 333"
    );
    let update_target = decode_wire(&S2cNpcCustomCampSync {
        id: target9_id,
        custom_camp: 222,
    });
    sync.handle_packet(&mut world, &update_target, 3);
    for (doing, raw) in [
        (NpcDoing::Stand, 0x4),
        (NpcDoing::Death, 0x10),
        (NpcDoing::Corpse, 0x10),
    ] {
        world.get_mut(target9).expect("kind-9 target").doing = doing;
        assert_eq!(
            world.evaluate_relation(Some(viewer8), Some(target9), &ctx),
            RelationOutcome::Raw(RelationRaw(raw)),
            "custom result 4 takes precedence, target doing {doing:?}"
        );
    }

    sync.handle_packet(&mut world, &pair_packet(8), 4);
    for doing in [NpcDoing::Stand, NpcDoing::Death, NpcDoing::Corpse] {
        world.get_mut(target9).expect("kind-9 target").doing = doing;
        assert_eq!(
            world.evaluate_relation(Some(viewer8), Some(target9), &ctx),
            RelationOutcome::ConservativeUnknown {
                reason: "conditional peace block owned by Task-11-06-36",
            },
            "custom result 8 takes precedence, target doing {doing:?}"
        );
    }

    sync.handle_packet(&mut world, &pair_packet(-1), 5);
    world.get_mut(target9).expect("kind-9 target").doing = NpcDoing::Stand;
    assert!(world.set_local_player(viewer5));
    assert_eq!(
        world.evaluate_relation(Some(viewer9), Some(target9), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1)),
        "ordinary 0x24 VerifiedAbsent viewer reaches non-player tail"
    );
    assert_eq!(
        world.evaluate_relation(Some(viewer5), Some(target5), &ctx),
        RelationOutcome::ConservativeUnknown {
            reason: "viewer counterpart provenance unavailable before rows 3-5",
        },
        "unverified set_local_player viewer stays ConservativeUnknown"
    );
}
