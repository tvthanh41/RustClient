//! Social relation predicate tests for row-3 / row-8 team shortcuts and `0x39` roster lifecycle
//! (TASK-11-06-51).
//! Evidence: `docs/evidence/social-relation-predicates.md`.
//! Shared fixtures: `relation_common`.

#[allow(dead_code)]
mod relation_common;

use jx2_protocol::combat::S2cPlayerPkSync;
use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
use jx2_protocol::npc::{
    NpcMinFlags, PackedNpcPosition, S2cCustomCampPairSync, S2cNpcCustomCampSync, S2cNpcMinSync,
    S2cNpcPosMinSync, S2cNpcRemoveSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::social::S2cTeamSync;
use jx2_protocol::{EncodePacket, PacketWriter};
use jx2_world::{
    evaluate_verified_prefix_with_lookup, CustomCampTable, LinkedEntityRef, LocalPkRelationView,
    LocalTeamState, NpcDoing, NpcKind, NpcTemplateTable, RelationContext, RelationOutcome,
    RelationRaw, TeamMembership, TeamRosterAuthority, ViewerCounterpartView, WorldState,
    WorldSyncHandler, NPC_FLAG_TEAM_LEADER_BIT, NPC_FLAG_TEAM_SNAPSHOT_BIT,
    RELATION_RAW_OBSERVED_NEUTRAL, RELATION_RAW_PLAYER_CAMP_ZERO, RELATION_RAW_TARGET_DOING_5_6,
    TEAM_MEMBER_EVENT_PAYLOAD_LEN, TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN, TEAM_SNAPSHOT_NAME_STRIDE,
};

use relation_common::{npc_normal_packet_with_custom, test_entity};

fn decode_wire<P: EncodePacket>(dispatcher: &mut ProtocolDispatcher, packet: &P) -> ServerPacket {
    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).expect("encode S2C packet");
    dispatcher
        .decode_s2c(writer.as_slice())
        .expect("decode S2C packet")
}

fn sync_world_packet(
    dispatcher: &mut ProtocolDispatcher,
    subworld_id: u32,
    region_id: u32,
) -> ServerPacket {
    decode_wire(
        dispatcher,
        &S2cSyncWorld {
            subworld_id,
            region_id,
            weather: 0,
            reserved: [0; 4],
        },
    )
}

fn player_normal_packet(
    dispatcher: &mut ProtocolDispatcher,
    player_id: u32,
    camp: u8,
) -> ServerPacket {
    decode_wire(
        dispatcher,
        &S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
            camp,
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
        },
    )
}

fn team_snapshot_payload(leader_id: u32, count_override: Option<u32>, members: &[u32]) -> Vec<u8> {
    let count = count_override.unwrap_or(members.len() as u32);
    let mut payload =
        vec![0u8; TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + members.len() * TEAM_SNAPSHOT_NAME_STRIDE];
    payload[0..4].copy_from_slice(&leader_id.to_le_bytes());
    payload[4..8].copy_from_slice(&count.to_le_bytes());
    for (i, &member_id) in members.iter().enumerate() {
        let id_off = 9 + i * 4;
        payload[id_off..id_off + 4].copy_from_slice(&member_id.to_le_bytes());
        let name_off = TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + i * TEAM_SNAPSHOT_NAME_STRIDE;
        let label = format!("M{member_id}");
        let bytes = label.as_bytes();
        let copy_len = bytes.len().min(TEAM_SNAPSHOT_NAME_STRIDE - 1);
        payload[name_off..name_off + copy_len].copy_from_slice(&bytes[..copy_len]);
    }
    payload
}

fn team_member_event_payload(member_id: u32, occupied: bool) -> Vec<u8> {
    let mut payload = vec![0u8; TEAM_MEMBER_EVENT_PAYLOAD_LEN];
    payload[0..4].copy_from_slice(&member_id.to_le_bytes());
    if occupied {
        payload[8] = b'P';
    }
    payload
}

fn team_sync_packet(
    dispatcher: &mut ProtocolDispatcher,
    sub_cmd: u8,
    payload: Vec<u8>,
) -> ServerPacket {
    decode_wire(dispatcher, &S2cTeamSync::new(sub_cmd, payload))
}

fn pos_min_flag_packet(
    dispatcher: &mut ProtocolDispatcher,
    id: u32,
    camp: u8,
    flag_40000: bool,
    flag_8000000: bool,
) -> ServerPacket {
    let mut flags1 = u16::from(camp & 0x7);
    if flag_8000000 {
        flags1 |= 1 << 5;
    }
    if flag_40000 {
        flags1 |= 1 << 7;
    }
    decode_wire(
        dispatcher,
        &S2cNpcPosMinSync {
            id,
            position: PackedNpcPosition {
                mps_x: 100 * 32,
                mps_y: 100 * 32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1,
            flags2: 0,
        },
    )
}

fn min_sync_flag_packet(
    dispatcher: &mut ProtocolDispatcher,
    id: u32,
    camp: u8,
    flag_40000: bool,
    flag_8000000: bool,
) -> ServerPacket {
    decode_wire(
        dispatcher,
        &S2cNpcMinSync {
            id,
            life_percent: 100,
            dir: 0,
            flags: NpcMinFlags {
                camp_raw: 0,
                value3: camp & 0x7,
                flag2: 0,
                bit14: false,
                bit15: true,
                bit28: false,
                bit29: flag_8000000,
                bit30: flag_40000,
            },
        },
    )
}

fn custom_pair_packet(
    dispatcher: &mut ProtocolDispatcher,
    key1: u32,
    key2: u32,
    value: i32,
) -> ServerPacket {
    decode_wire(dispatcher, &S2cCustomCampPairSync { key1, key2, value })
}

#[test]
fn team_shortcuts_use_the_resolved_viewer_roster() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    let pkt_world = sync_world_packet(&mut dispatcher, 1, 0);
    sync.handle_packet(&mut world, &pkt_world, 0);

    const ID_A: u32 = 1001;
    const ID_B: u32 = 1002;
    const ID_C: u32 = 1003;

    // Spawn local player A via 0x23 (nonzero camp, custom camp 111) and remote players
    // B (member, nonzero camp, custom 222) and C (non-member, nonzero camp, custom 333) via 0x24.
    let pkt_a = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a, 1);
    let pkt_a_custom = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: ID_A,
            custom_camp: 111,
        },
    );
    sync.handle_packet(&mut world, &pkt_a_custom, 2);

    let pkt_b = npc_normal_packet_with_custom(ID_B, 5, 2, 0, 0, [0; 5], 0, 222);
    sync.handle_packet(&mut world, &pkt_b, 3);
    let pkt_c = npc_normal_packet_with_custom(ID_C, 5, 3, 0, 0, [0; 5], 0, 333);
    sync.handle_packet(&mut world, &pkt_c, 4);

    let key_a = world.get_by_dw_id(ID_A).expect("player A spawned");
    let key_b = world.get_by_dw_id(ID_B).expect("player B spawned");
    let key_c = world.get_by_dw_id(ID_C).expect("player C spawned");

    // Deliver valid 0x39 subtype 5 snapshot [A, B].
    let pkt_snap = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B]),
    );
    sync.handle_packet(&mut world, &pkt_snap, 5);
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::Member);
    assert_eq!(world.local_team_membership(ID_C), TeamMembership::NotMember);

    // Row 3 (team_shortcut = Some(true)): beats custom-camp (111, 222) = 8 and target flags 0x40000/0x8000000.
    let pkt_pair_8 = custom_pair_packet(&mut dispatcher, 111, 222, 8);
    sync.handle_packet(&mut world, &pkt_pair_8, 6);
    let pkt_b_flags = pos_min_flag_packet(&mut dispatcher, ID_B, 2, true, true);
    sync.handle_packet(&mut world, &pkt_b_flags, 7);

    let ctx_row3 = RelationContext::without_peace().with_team_shortcut(true);
    for (doing, expected_raw) in [
        (NpcDoing::Stand, RELATION_RAW_PLAYER_CAMP_ZERO),
        (NpcDoing::Death, RELATION_RAW_TARGET_DOING_5_6),
        (NpcDoing::Corpse, RELATION_RAW_TARGET_DOING_5_6),
    ] {
        world.get_mut(key_b).expect("player B").doing = doing;
        assert_eq!(
            world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row3),
            RelationOutcome::Raw(RelationRaw(expected_raw)),
            "row 3 must beat rows 4-6 when team_shortcut = Some(true), doing {doing:?}"
        );
    }
    world.get_mut(key_b).expect("player B").doing = NpcDoing::Stand;

    // Unavailable arg3 (team_shortcut = None): (A, B) stays ConservativeUnknown, while
    // (A, C) (known miss) still falls through to custom-camp (111, 333) = 4 -> Raw(0x4).
    let pkt_pair_ac = custom_pair_packet(&mut dispatcher, 111, 333, 4);
    sync.handle_packet(&mut world, &pkt_pair_ac, 8);
    let ctx_none = RelationContext::without_peace();
    assert!(
        matches!(
            world.evaluate_relation(Some(key_a), Some(key_b), &ctx_none),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "unavailable arg3 must keep row-3 member unknown"
    );
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_c), &ctx_none),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "known non-member C with arg3 = None must fall through to custom-camp 4"
    );

    // Clear flags and conflicting custom-camp pair for Row 8 checks (team_shortcut = Some(false)).
    let pkt_clear_flags = pos_min_flag_packet(&mut dispatcher, ID_B, 2, false, false);
    sync.handle_packet(&mut world, &pkt_clear_flags, 9);
    let pkt_clear_pair = custom_pair_packet(&mut dispatcher, 111, 222, -1);
    sync.handle_packet(&mut world, &pkt_clear_pair, 10);

    let ctx_row8 = RelationContext::without_peace().with_team_shortcut(false);
    for (doing, expected_raw) in [
        (NpcDoing::Stand, RELATION_RAW_PLAYER_CAMP_ZERO),
        (NpcDoing::Death, RELATION_RAW_TARGET_DOING_5_6),
        (NpcDoing::Corpse, RELATION_RAW_TARGET_DOING_5_6),
    ] {
        world.get_mut(key_b).expect("player B").doing = doing;
        assert_eq!(
            world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row8),
            RelationOutcome::Raw(RelationRaw(expected_raw)),
            "row 8 must return {expected_raw:#x} when flags/custom-camp are clear, doing {doing:?}"
        );
    }
    world.get_mut(key_b).expect("player B").doing = NpcDoing::Stand;

    // Precedence over custom-camp (111, 222) = 8 and Row 8 (team_shortcut = Some(false)):
    // target flag 0x40000 via 0x25 -> Raw(0x4) (beating custom-camp 8 and Row 8).
    let pkt_pair_8_before_flags = custom_pair_packet(&mut dispatcher, 111, 222, 8);
    sync.handle_packet(&mut world, &pkt_pair_8_before_flags, 11);
    let pkt_flag_40000 = pos_min_flag_packet(&mut dispatcher, ID_B, 2, true, false);
    sync.handle_packet(&mut world, &pkt_flag_40000, 12);
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row8),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "0x25 target flag 0x40000 (row 4) must beat custom-camp 8 and row 8"
    );
    // Clear (111, 222) so row 8 (Raw(0x4)) is the sole fallback, then set 0x8000000 via 0x6d:
    // Row 5 must return ConservativeUnknown without peace and Raw(0x8) with (false, false).
    let pkt_clear_pair_before_row5 = custom_pair_packet(&mut dispatcher, 111, 222, -1);
    sync.handle_packet(&mut world, &pkt_clear_pair_before_row5, 13);
    let pkt_flag_8000000 = min_sync_flag_packet(&mut dispatcher, ID_B, 2, false, true);
    sync.handle_packet(&mut world, &pkt_flag_8000000, 14);
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row8),
        RelationOutcome::ConservativeUnknown {
            reason: "unobserved conditional peace input",
        },
        "0x6d target flag 0x8000000 (row 5) must hold at conditional peace when peace inputs are absent"
    );
    let ctx_row8_hostile = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row8_hostile),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "0x6d target flag 0x8000000 (row 5) must beat row 8's 0x4 when peace is (false, false)"
    );
    // Clear flags -> Row 8 (Raw(0x4)) restored; then set (111, 222) = 8 -> ConservativeUnknown.
    let pkt_clear_min = min_sync_flag_packet(&mut dispatcher, ID_B, 2, false, false);
    sync.handle_packet(&mut world, &pkt_clear_min, 15);
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row8_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "clearing 0x8000000 must restore row 8's 0x4"
    );
    let pkt_pair_8_again = custom_pair_packet(&mut dispatcher, 111, 222, 8);
    sync.handle_packet(&mut world, &pkt_pair_8_again, 16);
    assert!(
        matches!(
            world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row8),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "custom-camp (111,222)=8 must take precedence over row 8"
    );

    // Viewer vs target roster: (B, A) with Some(true) and Some(false) must NOT return 0x4.
    for ctx in [&ctx_row3, &ctx_row8] {
        let outcome = world.evaluate_relation(Some(key_b), Some(key_a), ctx);
        assert_ne!(
            outcome.raw_value(),
            Some(RELATION_RAW_PLAYER_CAMP_ZERO),
            "target A's roster must not satisfy VerifiedAbsent viewer B"
        );
        assert!(matches!(
            outcome,
            RelationOutcome::ConservativeUnknown { .. }
        ));
    }

    // Remote counterpart (slot_index == 2) vs local slot 1:
    // Row 3 (Some(true)) accepts any bound slot; Row 8 (Some(false)) requires slot_index == 1.
    let mut viewer_p = test_entity(NpcKind::Player, NpcDoing::Stand, 0x901);
    viewer_p.camp = 1;
    viewer_p.custom_camp = Some(0);
    let mut target_p = test_entity(NpcKind::Player, NpcDoing::Stand, 0x902);
    target_p.camp = 2;
    target_p.custom_camp = Some(0);
    let empty_table = CustomCampTable::new();

    for (doing, expected_raw) in [
        (NpcDoing::Stand, RELATION_RAW_PLAYER_CAMP_ZERO),
        (NpcDoing::Death, RELATION_RAW_TARGET_DOING_5_6),
        (NpcDoing::Corpse, RELATION_RAW_TARGET_DOING_5_6),
    ] {
        target_p.doing = doing;
        assert_eq!(
            evaluate_verified_prefix_with_lookup(
                Some(&viewer_p),
                Some(&target_p),
                &ctx_row3,
                |_| None,
                &empty_table,
                |_, _| ViewerCounterpartView::Bound {
                    slot_index: 2,
                    target_membership: TeamMembership::Member,
                },
                LocalPkRelationView::Unavailable,
            ),
            RelationOutcome::Raw(RelationRaw(expected_raw)),
            "row 3 accepts remote slot_index == 2"
        );
    }
    target_p.doing = NpcDoing::Stand;
    assert!(
        matches!(
            evaluate_verified_prefix_with_lookup(
                Some(&viewer_p),
                Some(&target_p),
                &ctx_row8,
                |_| None,
                &empty_table,
                |_, _| ViewerCounterpartView::Bound {
                    slot_index: 2,
                    target_membership: TeamMembership::Member,
                },
                LocalPkRelationView::Unavailable,
            ),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "row 8 must reject slot_index != 1"
    );
    assert_eq!(
        evaluate_verified_prefix_with_lookup(
            Some(&viewer_p),
            Some(&target_p),
            &ctx_row8,
            |_| None,
            &empty_table,
            |_, _| ViewerCounterpartView::Bound {
                slot_index: 1,
                target_membership: TeamMembership::Member,
            },
            LocalPkRelationView::Unavailable,
        ),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "row 8 must accept slot_index == 1"
    );
}

#[test]
fn team_roster_lifecycle_preserves_relation_precedence() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    let pkt_world = sync_world_packet(&mut dispatcher, 1, 0);
    sync.handle_packet(&mut world, &pkt_world, 0);

    const ID_A: u32 = 2001;
    const ID_B: u32 = 2002;
    const ID_C: u32 = 2003;
    const ID_D: u32 = 2004;
    const ID_E: u32 = 2005;

    let pkt_a = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a, 1);
    let pkt_a_custom = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: ID_A,
            custom_camp: 111,
        },
    );
    sync.handle_packet(&mut world, &pkt_a_custom, 2);

    let pkt_b = npc_normal_packet_with_custom(ID_B, 5, 2, 0, 0, [0; 5], 0, 222);
    sync.handle_packet(&mut world, &pkt_b, 3);
    let pkt_c = npc_normal_packet_with_custom(ID_C, 5, 3, 0, 0, [0; 5], 0, 333);
    sync.handle_packet(&mut world, &pkt_c, 4);
    let pkt_d = npc_normal_packet_with_custom(ID_D, 5, 4, 0, 0, [0; 5], 0, 444);
    sync.handle_packet(&mut world, &pkt_d, 5);

    let key_a = world.get_by_dw_id(ID_A).expect("A spawned");
    let key_b = world.get_by_dw_id(ID_B).expect("B spawned");
    let key_d = world.get_by_dw_id(ID_D).expect("D spawned");

    let pkt_pair_ab = custom_pair_packet(&mut dispatcher, 111, 222, 4);
    sync.handle_packet(&mut world, &pkt_pair_ab, 6);

    let ctx_row3 = RelationContext::without_peace().with_team_shortcut(true);
    let ctx_none = RelationContext::without_peace();

    // 1. Atomic bounds: reject sub_cmd == 5 with count == 0, count == 9, and truncated payload.
    let initial_state = world.local_team_state().clone();
    let initial_flags = world.get(key_a).expect("A").entity_flags;

    let pkt_count_0 = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, Some(0), &[]),
    );
    sync.handle_packet(&mut world, &pkt_count_0, 7);
    assert_eq!(world.local_team_state(), &initial_state);
    assert_eq!(world.get(key_a).expect("A").entity_flags, initial_flags);

    let mut count_9_payload =
        team_snapshot_payload(ID_A, Some(9), &[ID_A, ID_B, ID_C, ID_D, 1, 2, 3, 4]);
    count_9_payload.extend_from_slice(&[0u8; TEAM_SNAPSHOT_NAME_STRIDE]);
    let pkt_count_9 = team_sync_packet(&mut dispatcher, 5, count_9_payload);
    sync.handle_packet(&mut world, &pkt_count_9, 8);
    assert_eq!(world.local_team_state(), &initial_state);

    let mut truncated_payload = team_snapshot_payload(ID_A, Some(2), &[ID_A, ID_B]);
    truncated_payload.pop();
    let pkt_truncated = team_sync_packet(&mut dispatcher, 5, truncated_payload);
    sync.handle_packet(&mut world, &pkt_truncated, 9);
    assert_eq!(world.local_team_state(), &initial_state);

    // 2. Initial snapshot (count = 3: [A, B, C], sets entity_flags & 0x2000 != 0) +
    //    active short refresh (count = 1: [A]) preserving trailing slots B and C!
    let pkt_snap_3 = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B, ID_C]),
    );
    sync.handle_packet(&mut world, &pkt_snap_3, 10);
    assert_ne!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_SNAPSHOT_BIT,
        0,
        "snapshot must set 0x2000 on local NPC"
    );
    assert!(world.local_team_state().is_active());
    assert_eq!(world.local_team_state().leader_id(), Some(ID_A));

    let pkt_snap_1 = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A]),
    );
    sync.handle_packet(&mut world, &pkt_snap_1, 11);
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::Member);
    assert_eq!(world.local_team_membership(ID_C), TeamMembership::Member);

    // 3. Subtype 6 notice leaves roster unchanged.
    let pre_notice = world.local_team_state().clone();
    let pkt_notice = team_sync_packet(&mut dispatcher, 6, vec![1, 2, 3, 4]);
    sync.handle_packet(&mut world, &pkt_notice, 12);
    assert_eq!(world.local_team_state(), &pre_notice);

    // 4. Subtype 0 add + duplicate rejection + subtype 1 remove + subtype 10 leader transfer.
    let pkt_add_d = team_sync_packet(&mut dispatcher, 0, team_member_event_payload(ID_D, true));
    sync.handle_packet(&mut world, &pkt_add_d, 13);
    assert_eq!(world.local_team_membership(ID_D), TeamMembership::Member);
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_d), &ctx_row3),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO))
    );

    let state_after_d = world.local_team_state().clone();
    let pkt_dup_d = team_sync_packet(&mut dispatcher, 0, team_member_event_payload(ID_D, true));
    sync.handle_packet(&mut world, &pkt_dup_d, 14);
    assert_eq!(world.local_team_state(), &state_after_d);

    // Remove B: B misses team and reaches custom-camp (111, 222) = 4 even with arg3 = None.
    assert!(matches!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_none),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    let pkt_rem_b = team_sync_packet(&mut dispatcher, 1, team_member_event_payload(ID_B, true));
    sync.handle_packet(&mut world, &pkt_rem_b, 15);
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::NotMember);
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_none),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "after removal, B misses row 3 and falls through to custom-camp (111,222)=4"
    );

    // Transfer leader to C (sub_cmd == 10), then remove C (sub_cmd == 1) -> all 8 slots clear!
    let mut xfer_payload = vec![0u8; 8];
    xfer_payload[0..4].copy_from_slice(&ID_C.to_le_bytes());
    let pkt_xfer = team_sync_packet(&mut dispatcher, 10, xfer_payload);
    sync.handle_packet(&mut world, &pkt_xfer, 16);
    assert_eq!(world.local_team_state().leader_id(), Some(ID_C));

    let pkt_rem_c = team_sync_packet(&mut dispatcher, 1, team_member_event_payload(ID_C, true));
    sync.handle_packet(&mut world, &pkt_rem_c, 17);
    assert_eq!(world.local_team_state().leader_id(), Some(0));
    assert_eq!(world.local_team_membership(ID_A), TeamMembership::NotMember);
    assert_eq!(world.local_team_membership(ID_D), TeamMembership::NotMember);
    if let LocalTeamState::Owned { slots, .. } = world.local_team_state() {
        assert!(slots.iter().all(|s| !s.occupied && s.dw_id == 0));
    } else {
        panic!("expected Owned local_team_state");
    }

    // Re-snapshot [A, B], remove A (sub_cmd == 1) -> roster deactivates (NotMember).
    let pkt_resnap = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B]),
    );
    sync.handle_packet(&mut world, &pkt_resnap, 18);
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::Member);

    let pkt_rem_a = team_sync_packet(&mut dispatcher, 1, team_member_event_payload(ID_A, true));
    sync.handle_packet(&mut world, &pkt_rem_a, 19);
    assert!(!world.local_team_state().is_active());
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::NotMember);

    // 5. Subtype 2 guards: enmity_state != 0 rejects cleanly while staying Authoritative;
    //    enmity_state == 0 activates authoritatively (`0x2000` + `0x800`);
    //    LocalPkRelationView::Unavailable downgrades -> subtype 3 clears & recovers.
    let mut enmity_payload = vec![0u8; 5];
    enmity_payload[0] = 2;
    enmity_payload[1..5].copy_from_slice(&ID_B.to_le_bytes());
    let pkt_enmity_on = decode_wire(&mut dispatcher, &S2cPlayerPkSync::new(3, enmity_payload));
    sync.handle_packet(&mut world, &pkt_enmity_on, 20);

    let pkt_create = team_sync_packet(&mut dispatcher, 2, Vec::new());
    sync.handle_packet(&mut world, &pkt_create, 21);
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative,
        "enmity_state != 0 must keep roster Authoritative and reject creation"
    );
    assert!(!world.local_team_state().is_active());
    assert_eq!(world.local_team_membership(ID_A), TeamMembership::NotMember);

    let pkt_enmity_off = decode_wire(&mut dispatcher, &S2cPlayerPkSync::new(4, vec![0; 5]));
    sync.handle_packet(&mut world, &pkt_enmity_off, 22);
    sync.handle_packet(&mut world, &pkt_create, 23);
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );
    assert!(world.local_team_state().is_active());
    assert_eq!(world.local_team_state().leader_id(), Some(ID_A));
    assert_eq!(world.local_team_membership(ID_A), TeamMembership::Member);
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::NotMember);
    assert_ne!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_SNAPSHOT_BIT,
        0
    );
    assert_ne!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_LEADER_BIT,
        0
    );

    let pkt_disband_created = team_sync_packet(&mut dispatcher, 3, Vec::new());
    sync.handle_packet(&mut world, &pkt_disband_created, 24);
    assert!(!world.local_team_state().is_active());
    assert_eq!(
        world.get(key_a).expect("A").entity_flags
            & (NPC_FLAG_TEAM_SNAPSHOT_BIT | NPC_FLAG_TEAM_LEADER_BIT),
        0
    );

    // Force LocalPkRelationView::Unavailable via detached 0x3A sub 3 + same-ID 0x23 rebind.
    let pkt_detach_pk = sync_world_packet(&mut dispatcher, 99, 0);
    sync.handle_packet(&mut world, &pkt_detach_pk, 25);
    let pkt_pk_detached = decode_wire(&mut dispatcher, &S2cPlayerPkSync::new(3, vec![0; 5]));
    sync.handle_packet(&mut world, &pkt_pk_detached, 26);
    let pkt_a_rebind_pk = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a_rebind_pk, 27);
    let pkt_a_custom_pk = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: ID_A,
            custom_camp: 111,
        },
    );
    sync.handle_packet(&mut world, &pkt_a_custom_pk, 28);
    let pkt_b_respawn_pk = npc_normal_packet_with_custom(ID_B, 5, 2, 0, 0, [0; 5], 0, 222);
    sync.handle_packet(&mut world, &pkt_b_respawn_pk, 29);
    let key_a = world.get_by_dw_id(ID_A).expect("A rebound");
    let key_b = world.get_by_dw_id(ID_B).expect("B respawned");
    assert_eq!(
        world.local_pk_relation_view(),
        LocalPkRelationView::Unavailable
    );

    sync.handle_packet(&mut world, &pkt_create, 30);
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Unavailable
    );
    assert_eq!(
        world.local_team_membership(ID_B),
        TeamMembership::Unavailable
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row3),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "Unavailable roster after Unavailable PK subtype 2 must keep (A, B) ConservativeUnknown"
    );

    let pkt_clear = team_sync_packet(&mut dispatcher, 3, Vec::new());
    sync.handle_packet(&mut world, &pkt_clear, 31);
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );
    assert!(!world.local_team_state().is_active());
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::NotMember);
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row3),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "subtype 3 recovery makes inactive roster Authoritative so (A, B) reaches custom-camp"
    );

    // 6. Lifecycle:
    // Re-snapshot [A, B], then 0x29 removing remote B removes scene entity B while preserving ID_B in local_team.
    let pkt_resnap_ab = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B]),
    );
    sync.handle_packet(&mut world, &pkt_resnap_ab, 22);
    let pkt_rem_npc_b = decode_wire(&mut dispatcher, &S2cNpcRemoveSync { id: ID_B });
    sync.handle_packet(&mut world, &pkt_rem_npc_b, 23);
    assert!(world.get_by_dw_id(ID_B).is_none());
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::Member);

    // 0x22 (SyncWorld) detaches stale EntityKey -> local_team_membership returns Unavailable.
    let pkt_world_2 = sync_world_packet(&mut dispatcher, 2, 0);
    sync.handle_packet(&mut world, &pkt_world_2, 24);
    assert_eq!(
        world.local_team_membership(ID_B),
        TeamMembership::Unavailable
    );

    // Same-ID 0x23 reattaches retained roster.
    let pkt_a_again = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a_again, 25);
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::Member);

    // Different-ID 0x23 invalidates the previous owner's roster.
    let pkt_e = player_normal_packet(&mut dispatcher, ID_E, 1);
    sync.handle_packet(&mut world, &pkt_e, 26);
    assert_eq!(world.local_team_state().owner_dw_id(), Some(ID_E));
    assert!(!world.local_team_state().is_active());
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::NotMember);
}

#[test]
fn detached_team_sync_invalidates_retained_roster_authority() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    const ID_A: u32 = 3001;
    const ID_B: u32 = 3002;
    const ID_C: u32 = 3003;
    const ID_E: u32 = 3005;

    let mut tick = 0u64;
    let mut next_tick = || {
        let t = tick;
        tick += 1;
        t
    };

    let ctx_row3 = RelationContext::without_peace().with_team_shortcut(true);

    // 1. Spawn local A (0x23, camp 1, custom 111), remote B (0x24, kind 5, camp 2, custom 222),
    //    register custom pair (111, 222) = 4, and deliver 0x39 subtype 5 [A, B].
    let pkt_world = sync_world_packet(&mut dispatcher, 1, 0);
    sync.handle_packet(&mut world, &pkt_world, next_tick());

    let pkt_a = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a, next_tick());
    let pkt_a_custom = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: ID_A,
            custom_camp: 111,
        },
    );
    sync.handle_packet(&mut world, &pkt_a_custom, next_tick());

    let pkt_b = npc_normal_packet_with_custom(ID_B, 5, 2, 0, 0, [0; 5], 0, 222);
    sync.handle_packet(&mut world, &pkt_b, next_tick());
    let pkt_pair = custom_pair_packet(&mut dispatcher, 111, 222, 4);
    sync.handle_packet(&mut world, &pkt_pair, next_tick());

    let pkt_snap = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B]),
    );
    sync.handle_packet(&mut world, &pkt_snap, next_tick());
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::Member);

    // 2. Send 0x22 followed by read-only 0x39 subtype 6 (plus metadata 12 and out-of-range 14)
    //    while detached, then same-ID 0x23(A) + 0x24(B) without 0x89(A) so A.custom_camp stays 0.
    let pkt_world_2 = sync_world_packet(&mut dispatcher, 2, 0);
    sync.handle_packet(&mut world, &pkt_world_2, next_tick());

    let pkt_notice = team_sync_packet(&mut dispatcher, 6, vec![1, 2, 3, 4]);
    sync.handle_packet(&mut world, &pkt_notice, next_tick());
    let pkt_meta = team_sync_packet(&mut dispatcher, 12, vec![1]);
    sync.handle_packet(&mut world, &pkt_meta, next_tick());
    let pkt_oob = team_sync_packet(&mut dispatcher, 14, Vec::new());
    sync.handle_packet(&mut world, &pkt_oob, next_tick());
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );

    let pkt_a_rebind = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a_rebind, next_tick());
    let pkt_b_respawn = npc_normal_packet_with_custom(ID_B, 5, 2, 0, 0, [0; 5], 0, 222);
    sync.handle_packet(&mut world, &pkt_b_respawn, next_tick());

    let key_a = world.get_by_dw_id(ID_A).expect("A rebound");
    let key_b = world.get_by_dw_id(ID_B).expect("B respawned");
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::Member);
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row3),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "read-only notice while detached must keep row 3 authoritative after same-ID rebind"
    );

    // 3. Send 0x22 followed by mutating 0x39 subtype 1 (remove B) while detached, then same-ID
    //    0x23(A) + 0x89(A, 111) + 0x24(B).
    let pkt_world_3 = sync_world_packet(&mut dispatcher, 3, 0);
    sync.handle_packet(&mut world, &pkt_world_3, next_tick());
    let pkt_rem_b = team_sync_packet(&mut dispatcher, 1, team_member_event_payload(ID_B, true));
    sync.handle_packet(&mut world, &pkt_rem_b, next_tick());
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Unavailable
    );

    let pkt_a_rebind_2 = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a_rebind_2, next_tick());
    let pkt_a_custom_2 = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: ID_A,
            custom_camp: 111,
        },
    );
    sync.handle_packet(&mut world, &pkt_a_custom_2, next_tick());
    let pkt_b_respawn_2 = npc_normal_packet_with_custom(ID_B, 5, 2, 0, 0, [0; 5], 0, 222);
    sync.handle_packet(&mut world, &pkt_b_respawn_2, next_tick());

    let key_a_2 = world.get_by_dw_id(ID_A).expect("A rebound after sub 1");
    let key_b_2 = world.get_by_dw_id(ID_B).expect("B respawned after sub 1");
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Unavailable
    );
    assert_eq!(
        world.local_team_membership(ID_B),
        TeamMembership::Unavailable
    );
    assert!(
        matches!(
            world.evaluate_relation(Some(key_a_2), Some(key_b_2), &ctx_row3),
            RelationOutcome::ConservativeUnknown { .. }
        ),
        "detached mutating 0x39 must block stale row-3 membership and fallthrough to custom-camp"
    );

    // 4. Recover via 0x39 subtype 3 (disband) while reattached -> custom-camp (111, 222) = 4 wins.
    let pkt_disband = team_sync_packet(&mut dispatcher, 3, Vec::new());
    sync.handle_packet(&mut world, &pkt_disband, next_tick());
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );
    assert!(!world.local_team_state().is_active());
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::NotMember);
    assert_eq!(
        world.evaluate_relation(Some(key_a_2), Some(key_b_2), &ctx_row3),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "subtype 3 recovery while attached restores NotMember and reaches custom-camp (111, 222) = 4"
    );

    // 5. Remaining membership-mutating subtypes (0, 2, 5, 10) also invalidate authority while detached.
    let mut xfer_payload = vec![0u8; 8];
    xfer_payload[0..4].copy_from_slice(&ID_B.to_le_bytes());
    let mutating_cases = [
        (0u8, team_member_event_payload(ID_C, true)),
        (2u8, Vec::new()),
        (5u8, team_snapshot_payload(ID_A, None, &[ID_A])),
        (10u8, xfer_payload),
    ];
    for (i, (sub_cmd, payload)) in mutating_cases.into_iter().enumerate() {
        let pkt_resnap = team_sync_packet(
            &mut dispatcher,
            5,
            team_snapshot_payload(ID_A, None, &[ID_A, ID_B]),
        );
        sync.handle_packet(&mut world, &pkt_resnap, next_tick());
        assert_eq!(
            world.local_team_state().authority(),
            TeamRosterAuthority::Authoritative
        );
        assert!(world.local_team_state().is_active());

        let pkt_detach = sync_world_packet(&mut dispatcher, 10 + i as u32, 0);
        sync.handle_packet(&mut world, &pkt_detach, next_tick());
        let pkt_mut = team_sync_packet(&mut dispatcher, sub_cmd, payload);
        sync.handle_packet(&mut world, &pkt_mut, next_tick());
        assert_eq!(
            world.local_team_state().authority(),
            TeamRosterAuthority::Unavailable,
            "detached mutating subtype {sub_cmd} must downgrade retained authority"
        );

        let pkt_rebind = player_normal_packet(&mut dispatcher, ID_A, 1);
        sync.handle_packet(&mut world, &pkt_rebind, next_tick());
        assert_eq!(
            world.local_team_state().authority(),
            TeamRosterAuthority::Unavailable
        );
        assert_eq!(
            world.local_team_membership(ID_B),
            TeamMembership::Unavailable
        );

        let pkt_recover = team_sync_packet(&mut dispatcher, 3, Vec::new());
        sync.handle_packet(&mut world, &pkt_recover, next_tick());
        assert_eq!(
            world.local_team_state().authority(),
            TeamRosterAuthority::Authoritative
        );
        assert!(!world.local_team_state().is_active());
    }

    // 6. Re-snapshot [A, B], send 0x22, send detached 0x39 subtype 3, then different-ID 0x23(E).
    let pkt_resnap_final = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B]),
    );
    sync.handle_packet(&mut world, &pkt_resnap_final, next_tick());
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::Member);

    let pkt_world_final = sync_world_packet(&mut dispatcher, 20, 0);
    sync.handle_packet(&mut world, &pkt_world_final, next_tick());
    let pkt_disband_detached = team_sync_packet(&mut dispatcher, 3, Vec::new());
    sync.handle_packet(&mut world, &pkt_disband_detached, next_tick());
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Unavailable
    );

    let pkt_e = player_normal_packet(&mut dispatcher, ID_E, 1);
    sync.handle_packet(&mut world, &pkt_e, next_tick());
    assert_eq!(world.local_team_state().owner_dw_id(), Some(ID_E));
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );
    assert!(!world.local_team_state().is_active());
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::NotMember);
}

#[test]
fn team_add_uses_highest_empty_slot_and_survives_short_refresh() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    const ID_A: u32 = 4001;
    const ID_B: u32 = 4002;
    const ID_C: u32 = 4003;
    const ID_D: u32 = 4004;
    const ID_E: u32 = 4005;

    let mut tick = 0u64;
    let mut next_tick = || {
        let t = tick;
        tick += 1;
        t
    };

    let pkt_world = sync_world_packet(&mut dispatcher, 1, 0);
    sync.handle_packet(&mut world, &pkt_world, next_tick());

    // Spawn local player A (0x23, camp 1, custom 111) and remote players B, C, D, E (0x24, nonzero
    // camps, distinct custom camps).
    let pkt_a = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a, next_tick());
    let pkt_a_custom = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: ID_A,
            custom_camp: 111,
        },
    );
    sync.handle_packet(&mut world, &pkt_a_custom, next_tick());

    for (id, camp, custom_camp) in [
        (ID_B, 2u8, 222u32),
        (ID_C, 3u8, 333u32),
        (ID_D, 4u8, 444u32),
        (ID_E, 5u8, 555u32),
    ] {
        let pkt = npc_normal_packet_with_custom(id, 5, camp, 0, 0, [0; 5], 0, custom_camp);
        sync.handle_packet(&mut world, &pkt, next_tick());
    }

    let key_a = world.get_by_dw_id(ID_A).expect("A spawned");
    let key_d = world.get_by_dw_id(ID_D).expect("D spawned");

    // 1. Initial 0x39 subtype 5 snapshot [A, B] (count = 2).
    let pkt_snap_2 = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B]),
    );
    sync.handle_packet(&mut world, &pkt_snap_2, next_tick());

    // 2. Deliver 0x39 subtype 0 adding D, then E -> highest unoccupied slots (7, then 6).
    let pkt_add_d = team_sync_packet(&mut dispatcher, 0, team_member_event_payload(ID_D, true));
    sync.handle_packet(&mut world, &pkt_add_d, next_tick());
    let pkt_add_e = team_sync_packet(&mut dispatcher, 0, team_member_event_payload(ID_E, true));
    sync.handle_packet(&mut world, &pkt_add_e, next_tick());

    if let LocalTeamState::Owned { slots, .. } = world.local_team_state() {
        assert_eq!(slots[7].dw_id, ID_D);
        assert!(slots[7].occupied);
        assert_eq!(slots[6].dw_id, ID_E);
        assert!(slots[6].occupied);
    } else {
        panic!("expected Owned local_team_state");
    }

    // 3. Active short refresh 0x39 subtype 5 [A, B, C] (count = 3) overwrites 0..3 and
    //    preserves D and E in slots 7 and 6, keeping Row 3 and Row 8 verdicts at Raw(0x4).
    let pkt_snap_3 = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B, ID_C]),
    );
    sync.handle_packet(&mut world, &pkt_snap_3, next_tick());

    if let LocalTeamState::Owned { slots, .. } = world.local_team_state() {
        assert_eq!(slots[7].dw_id, ID_D);
        assert!(slots[7].occupied);
        assert_eq!(slots[6].dw_id, ID_E);
        assert!(slots[6].occupied);
    } else {
        panic!("expected Owned local_team_state");
    }
    assert_eq!(world.local_team_membership(ID_D), TeamMembership::Member);
    assert_eq!(world.local_team_membership(ID_E), TeamMembership::Member);

    let ctx_row3 = RelationContext::without_peace().with_team_shortcut(true);
    let ctx_row8 = RelationContext::without_peace().with_team_shortcut(false);
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_d), &ctx_row3),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "surviving member D must satisfy row 3"
    );
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_d), &ctx_row8),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "surviving member D must satisfy row 8"
    );
}

#[test]
fn team_flag_2000_and_non_leader_self_removal_match_binary() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    const ID_A: u32 = 5001;
    const ID_B: u32 = 5002;
    const ID_C: u32 = 5003;

    let mut tick = 0u64;
    let mut next_tick = || {
        let t = tick;
        tick += 1;
        t
    };

    let pkt_world = sync_world_packet(&mut dispatcher, 1, 0);
    sync.handle_packet(&mut world, &pkt_world, next_tick());

    let pkt_a = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a, next_tick());
    let pkt_b = npc_normal_packet_with_custom(ID_B, 5, 2, 0, 0, [0; 5], 0, 222);
    sync.handle_packet(&mut world, &pkt_b, next_tick());
    let pkt_c = npc_normal_packet_with_custom(ID_C, 5, 3, 0, 0, [0; 5], 0, 333);
    sync.handle_packet(&mut world, &pkt_c, next_tick());

    let key_a = world.get_by_dw_id(ID_A).expect("A spawned");

    // 1. Inactive -> 0x39 sub 5 [B, A, C] (leader = B, owner = A): sets 0x2000.
    let pkt_snap_init = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_B, None, &[ID_B, ID_A, ID_C]),
    );
    sync.handle_packet(&mut world, &pkt_snap_init, next_tick());
    assert_ne!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_SNAPSHOT_BIT,
        0,
        "inactive -> active subtype 5 must set 0x2000"
    );

    // 2. Clear 0x2000 on A while active, then deliver active refresh 0x39 sub 5 [B, A]:
    //    active refresh must not re-set 0x2000.
    world.get_mut(key_a).expect("A").entity_flags &= !NPC_FLAG_TEAM_SNAPSHOT_BIT;
    let pkt_snap_refresh = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_B, None, &[ID_B, ID_A]),
    );
    sync.handle_packet(&mut world, &pkt_snap_refresh, next_tick());
    assert_eq!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_SNAPSHOT_BIT,
        0,
        "active subtype 5 refresh must not re-set 0x2000"
    );

    // 3. Re-set 0x2000 on A, then deliver 0x39 sub 1 removing A (non-leader self-removal):
    //    clears 0x2000, deactivates roster, and clears leader_id and all 8 slots.
    world.get_mut(key_a).expect("A").entity_flags |= NPC_FLAG_TEAM_SNAPSHOT_BIT;
    let pkt_self_remove =
        team_sync_packet(&mut dispatcher, 1, team_member_event_payload(ID_A, true));
    sync.handle_packet(&mut world, &pkt_self_remove, next_tick());
    assert_eq!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_SNAPSHOT_BIT,
        0,
        "non-leader self-removal must clear 0x2000"
    );
    assert!(!world.local_team_state().is_active());
    assert_eq!(world.local_team_state().leader_id(), None);
    if let LocalTeamState::Owned {
        leader_id, slots, ..
    } = world.local_team_state()
    {
        assert_eq!(*leader_id, 0);
        assert!(slots.iter().all(|s| s.dw_id == 0 && !s.occupied));
    } else {
        panic!("expected Owned local_team_state");
    }

    // 4. Re-snapshot 0x39 sub 5 [A, B] (sets 0x2000), then deliver 0x39 sub 3:
    //    clears 0x2000 and deactivates roster.
    let pkt_resnap = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B]),
    );
    sync.handle_packet(&mut world, &pkt_resnap, next_tick());
    assert_ne!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_SNAPSHOT_BIT,
        0
    );
    let pkt_disband = team_sync_packet(&mut dispatcher, 3, Vec::new());
    sync.handle_packet(&mut world, &pkt_disband, next_tick());
    assert_eq!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_SNAPSHOT_BIT,
        0,
        "active subtype 3 disband must clear 0x2000"
    );
    assert!(!world.local_team_state().is_active());

    // 5. While already inactive (Authoritative), set 0x2000 on A and deliver 0x39 sub 3:
    //    0x2000 must remain set (0x0055b023 skips 0x0055aac0).
    world.get_mut(key_a).expect("A").entity_flags |= NPC_FLAG_TEAM_SNAPSHOT_BIT;
    let pkt_disband_inactive = team_sync_packet(&mut dispatcher, 3, Vec::new());
    sync.handle_packet(&mut world, &pkt_disband_inactive, next_tick());
    assert_ne!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_SNAPSHOT_BIT,
        0,
        "already-inactive Authoritative subtype 3 must leave 0x2000 untouched"
    );
}

#[test]
fn pre_lookup_flags_require_viewer_counterpart() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    let mut tick = 0u64;
    let mut next_tick = || {
        let t = tick;
        tick += 1;
        t
    };

    let pkt_world = sync_world_packet(&mut dispatcher, 1, 0);
    sync.handle_packet(&mut world, &pkt_world, next_tick());

    const ID_A: u32 = 6001;
    const ID_B: u32 = 6002;
    const ID_M: u32 = 6003;

    // Spawn local player A (0x23, camp 1, custom 111), non-local player B (0x24, kind 5,
    // camp 2, custom 222), and non-local monster M (0x24, kind 0, camp 2, custom 333).
    let pkt_a = player_normal_packet(&mut dispatcher, ID_A, 1);
    sync.handle_packet(&mut world, &pkt_a, next_tick());
    let pkt_a_custom = decode_wire(
        &mut dispatcher,
        &S2cNpcCustomCampSync {
            id: ID_A,
            custom_camp: 111,
        },
    );
    sync.handle_packet(&mut world, &pkt_a_custom, next_tick());

    let pkt_b = npc_normal_packet_with_custom(ID_B, 5, 2, 0, 0, [0; 5], 0, 222);
    sync.handle_packet(&mut world, &pkt_b, next_tick());
    let pkt_m = npc_normal_packet_with_custom(ID_M, 0, 2, 0, 0, [0; 5], 0, 333);
    sync.handle_packet(&mut world, &pkt_m, next_tick());

    for (k1, k2, val) in [(111, 222, 8), (111, 333, 4), (222, 333, 8)] {
        let pkt_pair = custom_pair_packet(&mut dispatcher, k1, k2, val);
        sync.handle_packet(&mut world, &pkt_pair, next_tick());
    }

    let key_a = world.get_by_dw_id(ID_A).expect("A spawned");
    let key_b = world.get_by_dw_id(ID_B).expect("B spawned");
    let key_m = world.get_by_dw_id(ID_M).expect("M spawned");

    let ctx_hostile = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };

    // 1. Fresh zero-init fallthrough (U-52-1 / 0x0049c054): before 0x25/0x6d, (A, B) reaches
    //    custom-camp 8 -> Raw(0x8) and (A, M) reaches custom-camp 4 -> Raw(0x4).
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8))
    );
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_m), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO))
    );

    // 2. Row 4 (0x0004_0000): set via 0x25 flags1 bit 7 on B and 0x6d flags.bit30 on M.
    //    Set (111, 333) = 8 first so M's Row 4 outcome (0x4/0x10) contrasts with its fallback (0x8).
    let pkt_b_40000 = pos_min_flag_packet(&mut dispatcher, ID_B, 2, true, false);
    sync.handle_packet(&mut world, &pkt_b_40000, next_tick());
    let pkt_pair_m_8 = custom_pair_packet(&mut dispatcher, 111, 333, 8);
    sync.handle_packet(&mut world, &pkt_pair_m_8, next_tick());
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_m), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8))
    );
    let pkt_m_40000 = min_sync_flag_packet(&mut dispatcher, ID_M, 2, true, false);
    sync.handle_packet(&mut world, &pkt_m_40000, next_tick());

    for (target_key, label) in [(key_b, "player B via 0x25"), (key_m, "monster M via 0x6d")] {
        for (doing, expected) in [
            (NpcDoing::Stand, RELATION_RAW_PLAYER_CAMP_ZERO),
            (NpcDoing::Death, RELATION_RAW_TARGET_DOING_5_6),
            (NpcDoing::Corpse, RELATION_RAW_TARGET_DOING_5_6),
        ] {
            world.get_mut(target_key).expect("target").doing = doing;
            assert_eq!(
                world.evaluate_relation(Some(key_a), Some(target_key), &ctx_hostile),
                RelationOutcome::Raw(RelationRaw(expected)),
                "row 4 must return {expected:#x} for {label} ({doing:?})"
            );
        }
        world.get_mut(target_key).expect("target").doing = NpcDoing::Stand;
    }

    // 3. Row 5 (0x0800_0000): set (111, 333) = 4 and (111, 222) = 4 so Row 5 beats custom-camp 4,
    //    then clear 0x40000 and set 0x8000000 via 0x25 on M and 0x6d on B.
    for (k1, k2) in [(111, 333), (111, 222)] {
        let pkt_pair_4 = custom_pair_packet(&mut dispatcher, k1, k2, 4);
        sync.handle_packet(&mut world, &pkt_pair_4, next_tick());
    }
    let pkt_m_8000000 = pos_min_flag_packet(&mut dispatcher, ID_M, 2, false, true);
    sync.handle_packet(&mut world, &pkt_m_8000000, next_tick());
    let pkt_b_8000000 = min_sync_flag_packet(&mut dispatcher, ID_B, 2, false, true);
    sync.handle_packet(&mut world, &pkt_b_8000000, next_tick());

    for (target_key, label) in [(key_m, "monster M via 0x25"), (key_b, "player B via 0x6d")] {
        for (vp, tp) in [
            (Some(true), Some(false)),
            (Some(false), Some(true)),
            (Some(true), Some(true)),
        ] {
            let ctx_peace = RelationContext {
                viewer_peace: vp,
                target_peace: tp,
                team_shortcut: Some(false),
            };
            for doing in [NpcDoing::Stand, NpcDoing::Death, NpcDoing::Corpse] {
                world.get_mut(target_key).expect("target").doing = doing;
                assert_eq!(
                    world.evaluate_relation(Some(key_a), Some(target_key), &ctx_peace),
                    RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL)),
                    "row 5 peaceful for {label} ({doing:?})"
                );
            }
        }
        for (doing, expected) in [
            (NpcDoing::Stand, 0x8),
            (NpcDoing::Death, 0x20),
            (NpcDoing::Corpse, 0x20),
        ] {
            world.get_mut(target_key).expect("target").doing = doing;
            assert_eq!(
                world.evaluate_relation(Some(key_a), Some(target_key), &ctx_hostile),
                RelationOutcome::Raw(RelationRaw(expected)),
                "row 5 hostile for {label} ({doing:?})"
            );
        }
        world.get_mut(target_key).expect("target").doing = NpcDoing::Stand;
        for (vp, tp) in [(None, Some(false)), (Some(false), None), (None, None)] {
            let ctx_unobserved = RelationContext {
                viewer_peace: vp,
                target_peace: tp,
                team_shortcut: Some(false),
            };
            assert_eq!(
                world.evaluate_relation(Some(key_a), Some(target_key), &ctx_unobserved),
                RelationOutcome::ConservativeUnknown {
                    reason: "unobserved conditional peace input",
                },
                "row 5 absent peace for {label}"
            );
        }
    }

    // Restore (111, 222) = 8 immediately before Section 4.
    let pkt_restore_b_8 = custom_pair_packet(&mut dispatcher, 111, 222, 8);
    sync.handle_packet(&mut world, &pkt_restore_b_8, next_tick());

    // 4. Precedence:
    //    (a) With both 0x0004_0000 and 0x0800_0000 set on B, Row 4 wins over Row 5.
    let pkt_b_both = pos_min_flag_packet(&mut dispatcher, ID_B, 2, true, true);
    sync.handle_packet(&mut world, &pkt_b_both, next_tick());
    for (doing, expected) in [
        (NpcDoing::Stand, RELATION_RAW_PLAYER_CAMP_ZERO),
        (NpcDoing::Death, RELATION_RAW_TARGET_DOING_5_6),
        (NpcDoing::Corpse, RELATION_RAW_TARGET_DOING_5_6),
    ] {
        world.get_mut(key_b).expect("B").doing = doing;
        assert_eq!(
            world.evaluate_relation(Some(key_a), Some(key_b), &ctx_hostile),
            RelationOutcome::Raw(RelationRaw(expected)),
            "row 4 must take precedence over row 5 ({doing:?})"
        );
    }
    world.get_mut(key_b).expect("B").doing = NpcDoing::Stand;

    //    (b) With 0x39 snapshot [A, B] + team_shortcut = Some(true) and 0x0800_0000 set, Row 3 wins.
    let pkt_b_only_8000000 = min_sync_flag_packet(&mut dispatcher, ID_B, 2, false, true);
    sync.handle_packet(&mut world, &pkt_b_only_8000000, next_tick());
    let pkt_snap = team_sync_packet(
        &mut dispatcher,
        5,
        team_snapshot_payload(ID_A, None, &[ID_A, ID_B]),
    );
    sync.handle_packet(&mut world, &pkt_snap, next_tick());
    let ctx_row3_hostile = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(true),
    };
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row3_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO)),
        "row 3 must take precedence over row 5"
    );

    // 5. Clear fallthrough & local-target skip (U-52-1):
    //    Verify before/after transitions on B ((111, 222) = 8) and M ((111, 333) = 4) via 0x25 & 0x6d.
    let mut check_clear = |k, id, is_6d: bool, f4, f8, set_raw, clr_raw| {
        let mk = |d: &mut ProtocolDispatcher, b4, b8| {
            if is_6d {
                min_sync_flag_packet(d, id, 2, b4, b8)
            } else {
                pos_min_flag_packet(d, id, 2, b4, b8)
            }
        };
        let p_set = mk(&mut dispatcher, f4, f8);
        let p_clr = mk(&mut dispatcher, false, false);
        sync.handle_packet(&mut world, &p_set, next_tick());
        assert_eq!(
            world.evaluate_relation(Some(key_a), Some(k), &ctx_hostile),
            RelationOutcome::Raw(RelationRaw(set_raw))
        );
        sync.handle_packet(&mut world, &p_clr, next_tick());
        assert_eq!(
            world.evaluate_relation(Some(key_a), Some(k), &ctx_hostile),
            RelationOutcome::Raw(RelationRaw(clr_raw))
        );
    };
    let r4 = RELATION_RAW_PLAYER_CAMP_ZERO;
    check_clear(key_b, ID_B, false, true, false, r4, 0x8);
    check_clear(key_b, ID_B, true, true, true, r4, 0x8);
    check_clear(key_m, ID_M, false, false, true, 0x8, r4);
    check_clear(key_m, ID_M, true, false, true, 0x8, r4);

    //    Sending 0x25 and 0x6d with both flag bits targeting local A leaves bits clear.
    let pkt_a_25 = pos_min_flag_packet(&mut dispatcher, ID_A, 1, true, true);
    sync.handle_packet(&mut world, &pkt_a_25, next_tick());
    let pkt_a_6d = min_sync_flag_packet(&mut dispatcher, ID_A, 1, true, true);
    sync.handle_packet(&mut world, &pkt_a_6d, next_tick());
    assert_eq!(
        world.get(key_a).expect("A").entity_flags & (0x0004_0000 | 0x0800_0000),
        0,
        "local target A must skip 0x40000/0x8000000 writes from 0x25 and 0x6d"
    );

    // 6. Viewer-only counterpart gate & conservative unavailable provenance:
    //    With 0x0004_0000 set on M, VerifiedAbsent viewer B skips row 4 -> custom-camp (222, 333) = 8.
    let pkt_m_set_40000 = pos_min_flag_packet(&mut dispatcher, ID_M, 2, true, false);
    sync.handle_packet(&mut world, &pkt_m_set_40000, next_tick());
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_m), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "VerifiedAbsent viewer B must skip row 4 and reach custom-camp (222, 333) = 8"
    );
    //    (B, A) confirms target A's bound counterpart cannot satisfy viewer B.
    world.get_mut(key_a).expect("A").entity_flags |= 0x0004_0000;
    let ba_outcome = world.evaluate_relation(Some(key_b), Some(key_a), &ctx_hostile);
    world.get_mut(key_a).expect("A").entity_flags &= !0x0004_0000;
    assert_ne!(
        ba_outcome.raw_value(),
        Some(RELATION_RAW_PLAYER_CAMP_ZERO),
        "target A's bound counterpart must not satisfy VerifiedAbsent viewer B"
    );
    assert!(matches!(
        ba_outcome,
        RelationOutcome::ConservativeUnknown { .. }
    ));

    //    Marking B via set_local_player (non-0x23, Unavailable counterpart) keeps (B, M) unknown.
    assert!(world.set_local_player(key_b));
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_m), &ctx_hostile),
        RelationOutcome::ConservativeUnknown {
            reason: "viewer counterpart provenance unavailable before rows 4-5",
        }
    );

    // 7. Non-slot-1 / non-kind-5 viewer and target substitution via evaluate_verified_prefix_with_lookup:
    let empty_table = CustomCampTable::new();
    let slot2_view = |_: &_, _: &_| ViewerCounterpartView::Bound {
        slot_index: 2,
        target_membership: TeamMembership::NotMember,
    };
    for viewer_kind in [NpcKind::Player, NpcKind::Guard] {
        let mut viewer = test_entity(viewer_kind, NpcDoing::Stand, 0x701);
        viewer.camp = 1;
        viewer.custom_camp = Some(0);
        let mut target = test_entity(NpcKind::Player, NpcDoing::Stand, 0x702);
        target.camp = 2;
        target.custom_camp = Some(0);

        target.entity_flags = 0x0004_0000;
        for (doing, expected) in [
            (NpcDoing::Stand, RELATION_RAW_PLAYER_CAMP_ZERO),
            (NpcDoing::Death, RELATION_RAW_TARGET_DOING_5_6),
        ] {
            target.doing = doing;
            assert_eq!(
                evaluate_verified_prefix_with_lookup(
                    Some(&viewer),
                    Some(&target),
                    &ctx_hostile,
                    |_| None,
                    &empty_table,
                    slot2_view,
                    LocalPkRelationView::Unavailable,
                ),
                RelationOutcome::Raw(RelationRaw(expected)),
                "row 4 accepts slot_index == 2 for {viewer_kind:?}"
            );
        }

        target.entity_flags = 0x0800_0000;
        target.doing = NpcDoing::Stand;
        let ctx_peace = RelationContext {
            viewer_peace: Some(true),
            target_peace: Some(false),
            team_shortcut: Some(false),
        };
        assert_eq!(
            evaluate_verified_prefix_with_lookup(
                Some(&viewer),
                Some(&target),
                &ctx_peace,
                |_| None,
                &empty_table,
                slot2_view,
                LocalPkRelationView::Unavailable,
            ),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL)),
            "row 5 peaceful accepts slot_index == 2 for {viewer_kind:?}"
        );
        for (doing, expected) in [(NpcDoing::Stand, 0x8), (NpcDoing::Death, 0x20)] {
            target.doing = doing;
            assert_eq!(
                evaluate_verified_prefix_with_lookup(
                    Some(&viewer),
                    Some(&target),
                    &ctx_hostile,
                    |_| None,
                    &empty_table,
                    slot2_view,
                    LocalPkRelationView::Unavailable,
                ),
                RelationOutcome::Raw(RelationRaw(expected)),
                "row 5 hostile accepts slot_index == 2 for {viewer_kind:?}"
            );
        }
    }

    //    Substituted kind-4 target linked to a master with 0x0800_0000 + Death (while kind-4 has
    //    entity_flags = 0, Stand) -> Raw(0x20) with peace (false, false).
    let mut viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0x801);
    viewer.camp = 1;
    viewer.custom_camp = Some(0);
    let mut master = test_entity(NpcKind::Player, NpcDoing::Death, 0x802);
    master.camp = 2;
    master.custom_camp = Some(0);
    master.entity_flags = 0x0800_0000;
    let mut linked_target = test_entity(NpcKind::Other(4), NpcDoing::Stand, 0x803);
    linked_target.entity_flags = 0;
    linked_target.linked = LinkedEntityRef {
        key: Some(master.key),
        dw_id: master.dw_id,
    };
    assert_eq!(
        evaluate_verified_prefix_with_lookup(
            Some(&viewer),
            Some(&linked_target),
            &ctx_hostile,
            |k| (k == master.key).then_some(&master),
            &empty_table,
            slot2_view,
            LocalPkRelationView::Unavailable,
        ),
        RelationOutcome::Raw(RelationRaw(0x20)),
        "row 5 must read resolved_target.entity_flags and resolved_target_doing_5_or_6 after kind-4 substitution"
    );
}
