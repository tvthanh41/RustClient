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
    reason: "unobserved conditional peace input",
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
            PEACE_ENTRY,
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

#[test]
fn conditional_peace_requires_verified_entry_and_inputs() {
    use jx2_protocol::npc::S2cCustomCampPairSync;
    use jx2_protocol::player::{MoneyCandidate, RoleSex, S2cPlayerNormalSync};
    use jx2_protocol::social::S2cTeamSync;
    use jx2_world::{
        display_category_for_raw, RelationDisplay, RELATION_RAW_KIND6_GATE_DEFAULT,
        RELATION_RAW_OBSERVED_NEUTRAL, RELATION_RAW_PET_VIEWING_OWNER,
        RELATION_RAW_PLAYER_CAMP_ZERO, RELATION_RAW_SELF, RELATION_RAW_TARGET_DOING_5_6,
        TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN, TEAM_SNAPSHOT_NAME_STRIDE,
    };
    use relation_common::npc_normal_packet;

    fn decode_wire(packet: &impl EncodePacket) -> ServerPacket {
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer).expect("encode S2C packet");
        ProtocolDispatcher::new()
            .decode_s2c(writer.as_slice())
            .expect("decode S2C packet")
    }

    let (mut world, mut sync) = setup_world();
    let mut tick = 1u64;

    // 1. Spawn local player via 0x23 (`Bound(slot 1)`), remote player (verified absent),
    // monsters/NPCs, Dialoger, Pet, kind 7/12/8/9, and flagged/unflagged kind 13.
    let local_id = 1001;
    let remote_player_id = 1002;
    let camp0_player_id = 1003;
    let player_pkt = decode_wire(&S2cPlayerNormalSync {
        player_id: local_id,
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
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 100 * 32,
        map_y: 100 * 32,
        state_flags: 0x0001,
        attr_2_payload: 0,
        attr_3_payload: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "LocalHero".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        money_candidate: MoneyCandidate::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    });
    sync.handle_packet(&mut world, &player_pkt, tick);
    tick += 1;
    sync.handle_packet(
        &mut world,
        &decode_wire(&jx2_protocol::npc::S2cNpcCustomCampSync {
            id: local_id,
            custom_camp: 111,
        }),
        tick,
    );
    tick += 1;
    let local_player = world.get_by_dw_id(local_id).expect("local player");

    let remote_player = spawn(&mut world, &mut sync, remote_player_id, 5, 222);
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(camp0_player_id, 5, 0, 0, 0, [0; 5], 0, 333),
        tick,
    );
    tick += 1;
    let camp0_player = world.get_by_dw_id(camp0_player_id).expect("camp0 player");

    let monster0 = spawn(&mut world, &mut sync, 2001, 0, 444);
    let dialoger6 = spawn(&mut world, &mut sync, 2003, 6, 444);
    spawn(&mut world, &mut sync, 2004, 7, 444);
    let guard8 = spawn(&mut world, &mut sync, 2005, 8, 555);
    let kind9 = spawn(&mut world, &mut sync, 2006, 9, 666);
    let kind12 = spawn(&mut world, &mut sync, 2007, 12, 444);
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2008, 7, 1, 0, 0, [0; 5], local_id),
        tick,
    );
    tick += 1;
    let pet7 = world.get_by_dw_id(2008).expect("pet7");

    // Flagged kind 13 owned by `local_player` (`0x4000_0000` via aux_flag_0 = 1).
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2009, 13, 1, 0, 1, [0; 5], local_id),
        tick,
    );
    tick += 1;
    let flagged13 = world.get_by_dw_id(2009).expect("flagged13");

    // Kind-4 linked to `owner7` (kind 7) substitutes `resolved_viewer` to kind 7 (`0x00493e01`).
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3001,
            (4 << 16) | 1,
            (3200, 3200),
            100,
            5,
            state_raw_with_owner(2004, [0; 4]),
        ),
        tick,
    );
    tick += 1;
    let linked_to_kind7 = world.get_by_dw_id(3001).expect("linked_to_kind7");

    // 2. Test all four outcome classes + missing-input controls across the 7 verified peace entries.
    let peace_both_true = RelationContext {
        viewer_peace: Some(true),
        target_peace: Some(true),
        team_shortcut: None,
    };
    let peace_viewer_only = RelationContext {
        viewer_peace: Some(true),
        target_peace: Some(false),
        team_shortcut: None,
    };
    let peace_target_only = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(true),
        team_shortcut: None,
    };
    let peace_both_false = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: None,
    };
    let missing_contexts = [
        RelationContext::without_peace(),
        RelationContext {
            viewer_peace: Some(true),
            target_peace: None,
            team_shortcut: None,
        },
        RelationContext {
            viewer_peace: None,
            target_peace: Some(true),
            team_shortcut: None,
        },
        RelationContext {
            viewer_peace: Some(false),
            target_peace: None,
            team_shortcut: None,
        },
        RelationContext {
            viewer_peace: None,
            target_peace: Some(false),
            team_shortcut: None,
        },
    ];

    // Custom pair (555, 666) = 8 triggers row 6 peace for `(guard8, kind9)`.
    sync.handle_packet(
        &mut world,
        &decode_wire(&S2cCustomCampPairSync {
            key1: 555,
            key2: 666,
            value: 8,
        }),
        tick,
    );
    tick += 1;

    let peace_pairs: [(&str, EntityKey, EntityKey); 7] = [
        (
            "0x004936c5 kind-13 0x40000000 vs master",
            flagged13,
            local_player,
        ),
        (
            "0x004936e7 kind-13 0x40000000 vs kind 0..=4",
            flagged13,
            monster0,
        ),
        ("0x00493a3e custom result 8", guard8, kind9),
        ("0x00493a70 player vs kind 0..=4", remote_player, monster0),
        ("0x00493e01 kind 7 vs kind 0..=4", linked_to_kind7, monster0),
        ("0x00493e45 kind 0..=4 vs non-0..=4", monster0, guard8),
        ("0x00493e77 kind 12 vs kind 0..=4", kind12, monster0),
    ];

    for (label, viewer, target) in peace_pairs {
        for doing in [NpcDoing::Stand, NpcDoing::Death, NpcDoing::Corpse] {
            world.get_mut(target).expect("target").doing = doing;
            for ctx in &missing_contexts {
                assert_eq!(
                    world.evaluate_relation(Some(viewer), Some(target), ctx),
                    PEACE_ENTRY,
                    "{label}: missing peace input must stay ConservativeUnknown"
                );
            }
            for ctx in [&peace_both_true, &peace_viewer_only, &peace_target_only] {
                let outcome = world.evaluate_relation(Some(viewer), Some(target), ctx);
                assert_eq!(
                    outcome,
                    RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL)),
                    "{label}: either peace byte set must return 0x1"
                );
                assert_eq!(
                    display_category_for_raw(outcome.raw_value().unwrap()),
                    RelationDisplay::ObservedNeutral
                );
            }
            let clear_outcome =
                world.evaluate_relation(Some(viewer), Some(target), &peace_both_false);
            let expected_raw = match doing {
                NpcDoing::Stand => 0x8,
                NpcDoing::Death | NpcDoing::Corpse => 0x20,
                _ => unreachable!(),
            };
            assert_eq!(
                clear_outcome,
                RelationOutcome::Raw(RelationRaw(expected_raw)),
                "{label}: clear peace bytes with doing {doing:?} must return {expected_raw:#x}"
            );
            assert_eq!(
                display_category_for_raw(expected_raw),
                RelationDisplay::ConservativeUnknown,
                "existing display fallback keeps 0x8/0x20 in ConservativeUnknown"
            );
        }
        world.get_mut(target).expect("target").doing = NpcDoing::Stand;
    }

    // 3. Substituted pair whose original and resolved observations differ:
    // - Viewer kind 4 (`Stand`, linked -> `owner7` kind 7) vs target kind 4 (`Stand`, linked -> `monster0` kind 0, `Death`).
    //   Original `(4, 4)` would not enter `0x00493e01` and original target is `Stand`;
    //   resolved `(7, 0)` enters `0x00493e01` and reads `resolved_target_doing_5_or_6 == true` (`0x20`).
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3002,
            (4 << 16) | 1,
            (3200, 3200),
            100,
            5,
            state_raw_with_owner(2001, [0; 4]),
        ),
        tick,
    );
    tick += 1;
    let linked_to_kind0 = world.get_by_dw_id(3002).expect("linked_to_kind0");
    world.get_mut(monster0).expect("monster0").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(
            Some(linked_to_kind7),
            Some(linked_to_kind0),
            &peace_both_false
        ),
        RelationOutcome::Raw(RelationRaw(0x20)),
        "substituted pair (kind 7 -> kind 0 Death) uses resolved target doing"
    );
    // Contrast with early kind-13 route `0x004936e7`, which reads original target `linked_to_kind0`
    // (`Stand`) BEFORE target substitution -> returns `0x8` instead of `0x20`.
    assert_eq!(
        world.evaluate_relation(Some(flagged13), Some(linked_to_kind0), &peace_both_false),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "early kind-13 route uses original target doing before substitution"
    );
    world.get_mut(monster0).expect("monster0").doing = NpcDoing::Stand;

    // 4. Preserve earlier exits even when peace is supplied (true/true and false/false):
    for ctx in [&peace_both_true, &peace_both_false] {
        // Self (`0x2`)
        assert_eq!(
            world.evaluate_relation(Some(local_player), Some(local_player), ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_SELF))
        );
        // Viewer doing 5/6 (`0x1`)
        world.get_mut(local_player).expect("local").doing = NpcDoing::Death;
        assert_eq!(
            world.evaluate_relation(Some(local_player), Some(monster0), ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL))
        );
        world.get_mut(local_player).expect("local").doing = NpcDoing::Stand;
        // Kind-6 gate (`0x40` / `0x10`)
        assert_eq!(
            world.evaluate_relation(Some(local_player), Some(dialoger6), ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_KIND6_GATE_DEFAULT))
        );
        world.get_mut(dialoger6).expect("dialoger6").doing = NpcDoing::Death;
        assert_eq!(
            world.evaluate_relation(Some(local_player), Some(dialoger6), ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_TARGET_DOING_5_6))
        );
        world.get_mut(dialoger6).expect("dialoger6").doing = NpcDoing::Stand;
        // Pet ownership (`0x80000`) and non-player vs pet (`0x1`)
        assert_eq!(
            world.evaluate_relation(Some(pet7), Some(local_player), ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_PET_VIEWING_OWNER))
        );
        assert_eq!(
            world.evaluate_relation(Some(monster0), Some(pet7), ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL))
        );
        // Player camp-zero (`0x4`)
        assert_eq!(
            world.evaluate_relation(Some(local_player), Some(camp0_player), ctx),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO))
        );
    }

    // 5. Precedence controls:
    // - Custom result `4` wins over player-vs-0..=4 peace entry (`0x4` standing / `0x10` defeated).
    sync.handle_packet(
        &mut world,
        &decode_wire(&S2cCustomCampPairSync {
            key1: 222,
            key2: 444,
            value: 4,
        }),
        tick,
    );
    tick += 1;
    assert_eq!(
        world.evaluate_relation(Some(remote_player), Some(monster0), &peace_both_false),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "custom result 4 must precede player-vs-0..=4 conditional peace"
    );
    // - Row-3 team shortcut wins over custom result `8` even when peace is supplied.
    let mut team_payload =
        vec![0u8; TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + 2 * TEAM_SNAPSHOT_NAME_STRIDE];
    team_payload[0..4].copy_from_slice(&local_id.to_le_bytes());
    team_payload[4..8].copy_from_slice(&2u32.to_le_bytes());
    team_payload[9..13].copy_from_slice(&local_id.to_le_bytes());
    team_payload[13..17].copy_from_slice(&remote_player_id.to_le_bytes());
    team_payload[TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN] = b'L';
    team_payload[TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + TEAM_SNAPSHOT_NAME_STRIDE] = b'R';
    sync.handle_packet(
        &mut world,
        &decode_wire(&S2cTeamSync::new(5, team_payload)),
        tick,
    );
    sync.handle_packet(
        &mut world,
        &decode_wire(&S2cCustomCampPairSync {
            key1: 111,
            key2: 222,
            value: 8,
        }),
        tick + 1,
    );
    let team_and_peace = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(true),
    };
    assert_eq!(
        world.evaluate_relation(Some(local_player), Some(remote_player), &team_and_peace),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "row-3 team shortcut must precede custom result 8 conditional peace"
    );
    // - Missing earlier prerequisite (unobserved custom_camp or excluded early kind-13 player PK route)
    // stays ConservativeUnknown even when peace bytes are supplied.
    assert!(matches!(
        world.evaluate_relation(Some(flagged13), Some(remote_player), &peace_both_true),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    let mut missing_custom_viewer = world.get(remote_player).expect("remote").clone();
    missing_custom_viewer.custom_camp = None;
    assert!(matches!(
        jx2_world::evaluate_verified_prefix(
            Some(&missing_custom_viewer),
            Some(world.get(monster0).expect("monster0")),
            &peace_both_true,
        ),
        RelationOutcome::ConservativeUnknown { .. }
    ));
}
