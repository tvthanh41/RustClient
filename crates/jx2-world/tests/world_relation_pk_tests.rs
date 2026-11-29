//! Row-9 PK predicate integration tests (`0x00493aea..0x00493c37`, TASK-11-06-60).
//! Evidence: `docs/evidence/social-relation-predicates.md` claims 9-10 and 2026-11-23 addenda.
//! Shared fixtures: `relation_common`.

#[allow(dead_code)]
mod relation_common;

use jx2_protocol::combat::S2cPlayerPkSync;
use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
use jx2_protocol::npc::{PackedNpcPosition, S2cNpcCustomCampSync, S2cNpcPosMinSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{EncodePacket, PacketWriter};
use jx2_world::{
    evaluate_verified_prefix_with_lookup, CustomCampTable, LocalPkRelationView, NpcDoing, NpcKind,
    NpcTemplateTable, RelationContext, RelationOutcome, RelationRaw, TeamMembership,
    ViewerCounterpartView, WorldState, WorldSyncHandler, RELATION_RAW_MODE_GATE_200,
    RELATION_RAW_OBSERVED_NEUTRAL,
};

use relation_common::{npc_normal_packet_with_custom, test_entity};

const BLOCK_A_UNOBSERVED_MODE_REASON: &str = "unobserved viewer mode byte (+0x211) for rows 10-12";
const BLOCK_B_UNOBSERVED_MODE_REASON: &str =
    "unobserved target mode byte (+0x211) for row-12 final arm";

fn decode_wire<P: EncodePacket>(dispatcher: &mut ProtocolDispatcher, packet: &P) -> ServerPacket {
    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).expect("encode S2C packet");
    dispatcher
        .decode_s2c(writer.as_slice())
        .expect("decode S2C packet")
}

fn deliver_wire<P: EncodePacket>(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    packet: &P,
    tick: u64,
) {
    let decoded = decode_wire(dispatcher, packet);
    sync.handle_packet(world, &decoded, tick);
}

fn sync_world_packet(subworld_id: u32, region_id: u32) -> S2cSyncWorld {
    S2cSyncWorld {
        subworld_id,
        region_id,
        weather: 0,
        reserved: [0; 4],
    }
}

fn player_normal_packet(player_id: u32, camp: u8) -> S2cPlayerNormalSync {
    S2cPlayerNormalSync {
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

fn pos_min_flag_packet(id: u32, camp: u8, flag_8000000: bool) -> S2cNpcPosMinSync {
    let mut flags1 = u16::from(camp & 0x7);
    if flag_8000000 {
        flags1 |= 1 << 5;
    }
    S2cNpcPosMinSync {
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
    }
}

#[test]
fn row_9_pk_block_a_and_block_b_match_binary() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    let mut tick = 0u64;
    let mut next_tick = || {
        let t = tick;
        tick += 1;
        t
    };

    const ID_LOCAL: u32 = 6001;
    const ID_REMOTE_B: u32 = 6002;
    const ID_REMOTE_C: u32 = 6003;
    const ID_UNVERIFIED: u32 = 6004;

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &sync_world_packet(1, 0),
        next_tick(),
    );

    // Spawn local slot-1 player (0x23, camp 1, custom 111) and two remote players (0x24, nonzero
    // camps, distinct custom camps 222/333).
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal_packet(ID_LOCAL, 1),
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcCustomCampSync {
            id: ID_LOCAL,
            custom_camp: 111,
        },
        next_tick(),
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(ID_REMOTE_B, 5, 2, 0, 0, [0; 5], 0, 222),
        next_tick(),
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(ID_REMOTE_C, 5, 3, 0, 0, [0; 5], 0, 333),
        next_tick(),
    );

    let key_local = world.get_by_dw_id(ID_LOCAL).expect("local player spawned");
    let key_b = world.get_by_dw_id(ID_REMOTE_B).expect("remote B spawned");
    let key_c = world.get_by_dw_id(ID_REMOTE_C).expect("remote C spawned");

    let ctx_hostile = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };
    let ctx_viewer_peace = RelationContext {
        viewer_peace: Some(true),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };
    let ctx_no_peace = RelationContext::without_peace().with_team_shortcut(false);
    let block_a_fallthrough = RelationOutcome::ConservativeUnknown {
        reason: BLOCK_A_UNOBSERVED_MODE_REASON,
    };
    let block_b_fallthrough = RelationOutcome::ConservativeUnknown {
        reason: BLOCK_B_UNOBSERVED_MODE_REASON,
    };

    // -------------------------------------------------------------------------
    // 1. Block A (viewer == local slot 1, target == remote 0x24)
    // -------------------------------------------------------------------------

    // Mode 1 (id = target) must NOT trigger Row 9.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(1, ID_REMOTE_B)),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_b), &ctx_hostile),
        block_a_fallthrough,
        "0x3A sub-cmd 3 mode 1 must not trigger Row-9 Block A"
    );

    // Mode 2 (id = target) triggers Row-9 peace across doing/peace states.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(2, ID_REMOTE_B)),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_b), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "Block A mode 2 alive hostile -> Raw(0x8)"
    );
    for doing in [NpcDoing::Death, NpcDoing::Corpse] {
        world.get_mut(key_b).expect("remote B").doing = doing;
        assert_eq!(
            world.evaluate_relation(Some(key_local), Some(key_b), &ctx_hostile),
            RelationOutcome::Raw(RelationRaw(0x20)),
            "Block A mode 2 target doing {doing:?} -> Raw(0x20)"
        );
    }
    world.get_mut(key_b).expect("remote B").doing = NpcDoing::Stand;
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_b), &ctx_viewer_peace),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL)),
        "Block A mode 2 viewer_peace=true -> Raw(0x1)"
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_b), &ctx_no_peace),
        RelationOutcome::ConservativeUnknown {
            reason: "unobserved conditional peace input",
        },
        "Block A mode 2 without peace bytes -> unobserved conditional peace input"
    );

    // Wrong target (C when enmity_target_id == B) misses Row 9 and falls through.
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_c), &ctx_hostile),
        block_a_fallthrough,
        "Block A with wrong target ID must fall through to rows 10-12"
    );

    // Mode 0 clears enmity and returns (local, B) to fallthrough.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(0, 0)),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_b), &ctx_hostile),
        block_a_fallthrough,
        "0x3A sub-cmd 3 mode 0 must clear enmity and return to fallthrough"
    );

    // Mode 2 with wrong ID (id = C) misses (local, B) and falls through.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(2, ID_REMOTE_C)),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_b), &ctx_hostile),
        block_a_fallthrough,
        "Block A with enmity targeting other player must fall through for B"
    );

    // Sub-cmd 4 (active = 1) clears enmity_target_id = 0 -> falls through for B and C.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(4, pk_sub4_payload(1, ID_REMOTE_B)),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_local), Some(key_b), &ctx_hostile),
        block_a_fallthrough,
        "0x3A sub-cmd 4 zeroes enmity_target_id so live WorldState falls through"
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(4, pk_sub4_payload(0, 0)),
        next_tick(),
    );

    // Unit control: exercise_active=true with nonzero enmity_target_id == target.dw_id triggers Raw(0x8).
    let empty_table = CustomCampTable::new();
    let mut unit_viewer = test_entity(NpcKind::Player, NpcDoing::Stand, 0x901);
    unit_viewer.camp = 1;
    unit_viewer.custom_camp = Some(111);
    let mut unit_target = test_entity(NpcKind::Player, NpcDoing::Stand, 0x902);
    unit_target.camp = 2;
    unit_target.custom_camp = Some(222);
    assert_eq!(
        evaluate_verified_prefix_with_lookup(
            Some(&unit_viewer),
            Some(&unit_target),
            &ctx_hostile,
            |_| None,
            &empty_table,
            |v, _| {
                if v.key == unit_viewer.key {
                    ViewerCounterpartView::Bound {
                        slot_index: 1,
                        target_membership: TeamMembership::NotMember,
                    }
                } else {
                    ViewerCounterpartView::VerifiedAbsent
                }
            },
            LocalPkRelationView::Authoritative {
                enmity_state: 0,
                enmity_target_id: unit_target.dw_id,
                exercise_active: true,
            },
        ),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "exercise_active with matching enmity_target_id must trigger Row-9 Block A peace"
    );

    // -------------------------------------------------------------------------
    // 2. Block B (viewer == remote 0x24, target == local slot 1)
    // -------------------------------------------------------------------------

    // 0x3A sub-cmd 3 mode 2 (id = viewer B) triggers Block B peace (Raw(0x8) / Raw(0x20)).
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(2, ID_REMOTE_B)),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_local), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "Block B mode 2 matching viewer alive -> Raw(0x8)"
    );
    world.get_mut(key_local).expect("local").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_local), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x20)),
        "Block B mode 2 matching viewer with local target doing Death -> Raw(0x20)"
    );
    world.get_mut(key_local).expect("local").doing = NpcDoing::Stand;
    assert_eq!(
        world.evaluate_relation(Some(key_c), Some(key_local), &ctx_hostile),
        block_b_fallthrough,
        "Block B must fall through when enmity_target_id != viewer C"
    );

    // Clear enmity back to zero before testing opposite flag 0x0800_0000 on resolved_viewer.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(0, 0)),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_local), &ctx_hostile),
        block_b_fallthrough,
    );

    // Opposite flag 0x0800_0000 on resolved_viewer via 0x25 (flags1 bit 5) triggers Block B peace.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &pos_min_flag_packet(ID_REMOTE_B, 2, true),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_local), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x8)),
        "Block B with viewer flag 0x0800_0000 must trigger peace even with zero PK enmity"
    );
    world.get_mut(key_local).expect("local").doing = NpcDoing::Corpse;
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_local), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(0x20)),
        "Block B with viewer flag 0x0800_0000 and local target Corpse -> Raw(0x20)"
    );
    world.get_mut(key_local).expect("local").doing = NpcDoing::Stand;

    // Clear 0x0800_0000 on B via 0x25 and confirm fallthrough.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &pos_min_flag_packet(ID_REMOTE_B, 2, false),
        next_tick(),
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_local), &ctx_hostile),
        block_b_fallthrough,
    );

    // -------------------------------------------------------------------------
    // 3. Provenance & invalidation controls
    // -------------------------------------------------------------------------

    // 3a. Two 0x24-spawned remote players (VerifiedAbsent on both sides) bypass Row 9 and reach
    //     rows 10-12 (mv=0, mt=0 -> 0x200).
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_c), &ctx_hostile),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_MODE_GATE_200)),
        "two VerifiedAbsent 0x24 remote players must bypass Row 9 and reach rows 10-12"
    );

    // 3b. Remote viewer (VerifiedAbsent) vs unverified target (Unavailable) stays ConservativeUnknown.
    let mut unverified_seed =
        test_entity(NpcKind::Player, NpcDoing::Stand, u64::from(ID_UNVERIFIED));
    unverified_seed.camp = 4;
    unverified_seed.custom_camp = Some(444);
    let key_unverified = world
        .spawn_entity(unverified_seed)
        .expect("spawn unverified target");
    assert_eq!(
        world.evaluate_relation(Some(key_b), Some(key_unverified), &ctx_hostile),
        RelationOutcome::ConservativeUnknown {
            reason: "target counterpart provenance unavailable for row-9 block B",
        },
        "VerifiedAbsent viewer vs Unavailable target must not bypass Row-9 Block B"
    );

    // 3c. Detached 0x22 + 0x3A sub-cmd 3 + same-ID 0x23 rebind leaves local_pk Unavailable ->
    //     Row 9 returns ConservativeUnknown ("local PK state unavailable..."), never rows 10-12.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &sync_world_packet(2, 0),
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cPlayerPkSync::new(3, pk_sub3_payload(2, ID_REMOTE_B)),
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal_packet(ID_LOCAL, 1),
        next_tick(),
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcCustomCampSync {
            id: ID_LOCAL,
            custom_camp: 111,
        },
        next_tick(),
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet_with_custom(ID_REMOTE_B, 5, 2, 0, 0, [0; 5], 0, 222),
        next_tick(),
    );
    let key_local_rebound = world.get_by_dw_id(ID_LOCAL).expect("rebound local player");
    let key_b_rebound = world.get_by_dw_id(ID_REMOTE_B).expect("rebound remote B");

    assert_eq!(
        world.evaluate_relation(Some(key_local_rebound), Some(key_b_rebound), &ctx_hostile),
        RelationOutcome::ConservativeUnknown {
            reason: "local PK state unavailable for row-9 block A",
        },
        "Unavailable local_pk must stop Block A conservatively instead of falling through"
    );
    assert_eq!(
        world.evaluate_relation(Some(key_b_rebound), Some(key_local_rebound), &ctx_hostile),
        RelationOutcome::ConservativeUnknown {
            reason: "local PK state unavailable for row-9 block B",
        },
        "Unavailable local_pk must stop Block B conservatively instead of falling through"
    );
}
