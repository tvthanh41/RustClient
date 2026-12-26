//! Entity visibility eligibility policy tests (`0x004efc87..0x004efe39`, `0x004ae060`, `0x004ae130`)
//! for TASK-11-06-06.
//!
//! Evidence: `docs/evidence/entity-visibility-resource-state.md` claims 5–10, 14–17, and 18–20.

use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
use jx2_protocol::npc::{
    NpcCommandKind, NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync,
    S2cNpcMinSync, S2cNpcNormalSync, S2cNpcPosMinSync, S2cNpcRemoveSync, S2cNpcSyncWithoutPos,
    S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::social::S2cTeamSync;
use jx2_protocol::{EncodePacket, PacketWriter};
use jx2_world::{
    is_entity_concealed, mode_fallback_allowed, CounterpartLookup, EntityVisibility, NpcDoing,
    NpcKind, NpcTemplateTable, TeamMembership, VisibilityOutcome, WorldState, WorldSyncHandler,
    TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN, TEAM_SNAPSHOT_NAME_STRIDE,
};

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

fn sync_world(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
) {
    deliver_wire(
        dispatcher,
        sync,
        world,
        &S2cSyncWorld {
            subworld_id: 100,
            region_id: 0x0003_0003,
            weather: 0,
            reserved: [0; 4],
        },
        1,
    );
}

fn player_normal(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    player_id: u32,
    state_flags: u16,
    tick: u64,
) {
    deliver_wire(
        dispatcher,
        sync,
        world,
        &S2cPlayerNormalSync {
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
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 100 * 32,
            map_y: 100 * 32,
            state_flags,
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
        tick,
    );
}

fn npc_normal(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    id: u32,
    kind: u8,
    master_id: u32,
    tick: u64,
) {
    deliver_wire(
        dispatcher,
        sync,
        world,
        &S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x: 100 * 32,
                mps_y: 100 * 32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind,
            series: 0,
            equipment: NpcNormalEquipRaw::default(),
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 1,
            command_params: [0; 5],
            aux_flags_57_5d: [0; 7],
            linked_npc_ids: [0; 5],
            master_id,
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
            name: format!("Npc{id}"),
        },
        tick,
    );
}

fn npc_pos_min(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    id: u32,
    flags1: u16,
    flags2: u16,
    tick: u64,
) {
    deliver_wire(
        dispatcher,
        sync,
        world,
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
            flags2,
        },
        tick,
    );
}

fn team_snapshot_payload(leader_id: u32, members: &[u32]) -> Vec<u8> {
    let mut payload =
        vec![0u8; TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + members.len() * TEAM_SNAPSHOT_NAME_STRIDE];
    payload[0..4].copy_from_slice(&leader_id.to_le_bytes());
    payload[4..8].copy_from_slice(&(members.len() as u32).to_le_bytes());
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

#[test]
fn visibility_policy_0x23_mask_1000_permits_model_and_overhead() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    sync_world(&mut dispatcher, &mut sync, &mut world);
    player_normal(&mut dispatcher, &mut sync, &mut world, 1001, 0x1001, 2);
    let local_key = world.get_by_dw_id(1001).expect("local player spawned");
    assert!(world.get(local_key).unwrap().hidden_by_state_flag);
    assert_eq!(
        world.evaluate_visibility(local_key),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );

    // Update with 0x1000 cleared still permits both outputs.
    player_normal(&mut dispatcher, &mut sync, &mut world, 1001, 0x0001, 3);
    assert!(!world.get(local_key).unwrap().hidden_by_state_flag);
    assert_eq!(
        world.evaluate_visibility(local_key),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
}

#[test]
fn visibility_policy_preserves_concealment_and_team_precedence() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    sync_world(&mut dispatcher, &mut sync, &mut world);
    player_normal(&mut dispatcher, &mut sync, &mut world, 1001, 0x0001, 2);
    let local_key = world.get_by_dw_id(1001).expect("local key");

    npc_normal(&mut dispatcher, &mut sync, &mut world, 2001, 5, 0, 3);
    npc_normal(&mut dispatcher, &mut sync, &mut world, 2002, 5, 0, 4);
    npc_normal(&mut dispatcher, &mut sync, &mut world, 2003, 5, 0, 5);
    npc_normal(&mut dispatcher, &mut sync, &mut world, 3001, 5, 0, 6);
    npc_normal(&mut dispatcher, &mut sync, &mut world, 3002, 7, 3001, 7);
    npc_normal(&mut dispatcher, &mut sync, &mut world, 3003, 7, 1001, 8);
    npc_normal(&mut dispatcher, &mut sync, &mut world, 3004, 5, 0, 9);

    let k2001 = world.get_by_dw_id(2001).unwrap();
    let k2002 = world.get_by_dw_id(2002).unwrap();
    let k2003 = world.get_by_dw_id(2003).unwrap();
    let k3001 = world.get_by_dw_id(3001).unwrap();
    let k3002 = world.get_by_dw_id(3002).unwrap();
    let k3003 = world.get_by_dw_id(3003).unwrap();
    let k3004 = world.get_by_dw_id(3004).unwrap();

    // 1. `0x25` flags2 sets `attr_c1 & 0x2` -> concealed & hidden from viewer.
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2001,
        1 << 4,
        0x0001,
        10,
    );
    assert!(is_entity_concealed(&world, k2001));
    assert_eq!(
        world.evaluate_visibility(k2001),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );

    // 2. `0x25` flags2 sets `attr_c1 & 0x4000` + `mode_val = 5` -> concealed & hidden when viewer mode_val = 0.
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2003,
        1 << 4,
        5 << 1,
        11,
    );
    assert!(is_entity_concealed(&world, k2003));
    assert_eq!(
        world.evaluate_visibility(k2003),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );

    // 3. Master recursion: concealed master 3001 conceals unconcealed pet 3002; removing 3001 falls through.
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        3001,
        1 << 4,
        0x0001,
        12,
    );
    assert!(is_entity_concealed(&world, k3001));
    assert!(is_entity_concealed(&world, k3002));
    assert_eq!(
        world.evaluate_visibility(k3002),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcRemoveSync { id: 3001 },
        13,
    );
    assert!(!is_entity_concealed(&world, k3002));
    assert_eq!(
        world.evaluate_visibility(k3002),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );

    // 4. `doing == Corpse` (via 0x26 cmd 0x09) and `doing == Death` un-conceal even with `attr_c1 & 0x2`.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcCommandSync {
            npc_id: 2001,
            cmd_kind: NpcCommandKind::Corpse,
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        },
        14,
    );
    assert_eq!(world.get(k2001).unwrap().doing, NpcDoing::Corpse);
    assert_ne!(world.get(k2001).unwrap().attr_c1 & 0x2, 0);
    assert!(!is_entity_concealed(&world, k2001));
    assert_eq!(
        world.evaluate_visibility(k2001),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
    world.get_mut(k2001).unwrap().doing = NpcDoing::Death;
    assert!(!is_entity_concealed(&world, k2001));
    assert_eq!(
        world.evaluate_visibility(k2001),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );

    // 5. Early access grants: slot-1 target (from non-self viewer), self (non-slot-1), master->pet, pet->master.
    world.get_mut(local_key).unwrap().attr_c1 |= 0x0002;
    assert!(is_entity_concealed(&world, local_key));
    assert_eq!(
        world.evaluate_visibility_for_viewer(Some(k2002), local_key),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
    assert_eq!(
        world.evaluate_visibility(local_key),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
    world.get_mut(local_key).unwrap().attr_c1 &= !0x0002;

    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2002,
        1 << 4,
        0x0001,
        15,
    );
    assert_eq!(
        world.evaluate_visibility_for_viewer(Some(k2002), k2002),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        3003,
        1 << 4,
        0x0001,
        16,
    );
    assert_eq!(
        world.evaluate_visibility(k3003),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        3004,
        1 << 4,
        0x0001,
        17,
    );
    world.get_mut(k3003).unwrap().master.dw_id = 3004;
    assert_eq!(
        world.evaluate_visibility_for_viewer(Some(k3003), k3004),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );

    // 6. `0x39` team snapshot hit grants visibility; miss hides.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cTeamSync::new(5, team_snapshot_payload(1001, &[1001, 2002])),
        18,
    );
    assert_eq!(world.local_team_membership(2002), TeamMembership::Member);
    assert_eq!(
        world.evaluate_visibility(k2002),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cTeamSync::new(5, team_snapshot_payload(1001, &[1001, 3004])),
        19,
    );
    assert_eq!(world.local_team_membership(2002), TeamMembership::NotMember);
    assert_eq!(
        world.evaluate_visibility(k2002),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );

    // 7. Provisional target with `CounterpartLookup::Unavailable` returns ConservativeUnknown
    // even when the local viewer has an active team snapshot containing its dw_id.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcSyncWithoutPos {
            id: 4001,
            npc_setting_idx: 0xFFFF_0001,
            mps_x: 100 * 32,
            mps_y: 100 * 32,
            life_percent: 100,
            duration_s: 10,
            state_raw: [0; 8],
        },
        20,
    );
    let k4001 = world.get_by_dw_id(4001).expect("provisional 4001");
    assert_eq!(world.counterpart_for(k4001), CounterpartLookup::Unavailable);
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        4001,
        1 << 4,
        0x0001,
        21,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cTeamSync::new(5, team_snapshot_payload(1001, &[1001, 4001])),
        22,
    );
    assert!(matches!(
        world.evaluate_visibility(k4001),
        VisibilityOutcome::ConservativeUnknown { .. }
    ));

    // 8. `0x004ae2b0`-guarded `mode_val` equality (`attr_c1 == 0x4000`, nonzero matching mode_val).
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        1001,
        1 << 4,
        5 << 1,
        23,
    );
    assert!(mode_fallback_allowed(world.get(k2003).unwrap()));
    assert_eq!(
        world.evaluate_visibility(k2003),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
    // Mismatched viewer mode_val -> HIDDEN.
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        1001,
        1 << 4,
        6 << 1,
        24,
    );
    assert_eq!(
        world.evaluate_visibility(k2003),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );
    // Target `mode_val == 0` with `0x4000` still set -> HIDDEN even when viewer mode_val == 0.
    npc_pos_min(&mut dispatcher, &mut sync, &mut world, 2003, 1 << 4, 0, 25);
    world.get_mut(k2003).unwrap().attr_c1 = 0x4000;
    npc_pos_min(&mut dispatcher, &mut sync, &mut world, 1001, 1 << 4, 0, 26);
    assert_eq!(
        world.evaluate_visibility(k2003),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );
    // `attr_c1 & 2 != 0` blocks mode fallback even when mode_val matches (`5 == 5`).
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2003,
        1 << 4,
        (5 << 1) | 1,
        27,
    );
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        1001,
        1 << 4,
        5 << 1,
        28,
    );
    assert!(!mode_fallback_allowed(world.get(k2003).unwrap()));
    assert_eq!(
        world.evaluate_visibility(k2003),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );
    // `attr_c2 & 1 != 0` also blocks mode fallback (`0x004ae2ff..0x004ae309`).
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2003,
        1 << 4,
        5 << 1,
        29,
    );
    world.get_mut(k2003).unwrap().attr_c2 = 0x0001;
    assert!(!mode_fallback_allowed(world.get(k2003).unwrap()));
    world.get_mut(k2003).unwrap().attr_c2 = 0;

    // 9. Unavailable local roster (detached counterpart via `unbind_local_player_counterpart(false)` + detached `0x39` + same-ID `0x23`):
    // `attr_c1 & 2` returns ConservativeUnknown, whereas `mode_fallback_allowed` matching mode_val grants BOTH.
    world.unbind_local_player_counterpart(false);
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cTeamSync::new(5, team_snapshot_payload(1001, &[1001, 2002])),
        30,
    );
    player_normal(&mut dispatcher, &mut sync, &mut world, 1001, 0x0001, 31);
    npc_normal(&mut dispatcher, &mut sync, &mut world, 2002, 5, 0, 32);
    npc_normal(&mut dispatcher, &mut sync, &mut world, 2003, 5, 0, 33);
    let k2002_re = world.get_by_dw_id(2002).unwrap();
    let k2003_re = world.get_by_dw_id(2003).unwrap();
    assert_eq!(
        world.local_team_membership(2002),
        TeamMembership::Unavailable
    );
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2002,
        1 << 4,
        0x0001,
        34,
    );
    assert_eq!(
        world.evaluate_visibility(k2002_re),
        VisibilityOutcome::ConservativeUnknown {
            reason: "local team roster authority unavailable",
        }
    );
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2003,
        1 << 4,
        5 << 1,
        35,
    );
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        1001,
        1 << 4,
        5 << 1,
        36,
    );
    assert_eq!(
        world.evaluate_visibility(k2003_re),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
}

#[test]
fn visibility_policy_applies_attr_c2_and_kind11_output_gates() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    sync_world(&mut dispatcher, &mut sync, &mut world);

    // Missing local viewer -> HIDDEN even for normal entity.
    npc_normal(&mut dispatcher, &mut sync, &mut world, 2001, 5, 0, 2);
    let k2001 = world.get_by_dw_id(2001).unwrap();
    assert_eq!(
        world.evaluate_visibility(k2001),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );

    // Login local player (`0x23`).
    player_normal(&mut dispatcher, &mut sync, &mut world, 1001, 0x0001, 3);
    let local_key = world.get_by_dw_id(1001).unwrap();

    // `attr_c2 & 1` on local slot-1 -> model false, overhead true.
    world.get_mut(local_key).unwrap().attr_c2 |= 0x0001;
    assert_eq!(
        world.evaluate_visibility(local_key),
        VisibilityOutcome::Decided(EntityVisibility {
            model: false,
            overhead: true,
        })
    );

    // `attr_c2 & 1` on `VerifiedAbsent` remote entity conceals itself and its unconcealed pet,
    // and remains HIDDEN via the unconditional output gate even when `doing == Death`.
    npc_normal(&mut dispatcher, &mut sync, &mut world, 2005, 7, 2001, 4);
    let k2005 = world.get_by_dw_id(2005).unwrap();
    world.get_mut(k2001).unwrap().attr_c2 |= 0x0001;
    assert!(is_entity_concealed(&world, k2001));
    assert!(is_entity_concealed(&world, k2005));
    assert_eq!(
        world.evaluate_visibility(k2005),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );
    assert_eq!(
        world.evaluate_visibility(k2001),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );
    world.get_mut(k2001).unwrap().doing = NpcDoing::Death;
    assert!(!is_entity_concealed(&world, k2001));
    assert!(!is_entity_concealed(&world, k2005));
    assert_eq!(
        world.evaluate_visibility(k2005),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
    assert_eq!(
        world.evaluate_visibility(k2001),
        VisibilityOutcome::Decided(EntityVisibility::HIDDEN)
    );

    // `attr_c2 & 1` on `Unavailable` provisional entity -> ConservativeUnknown.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcSyncWithoutPos {
            id: 4001,
            npc_setting_idx: 0xFFFF_0001,
            mps_x: 100 * 32,
            mps_y: 100 * 32,
            life_percent: 100,
            duration_s: 10,
            state_raw: [0; 8],
        },
        5,
    );
    let k4001 = world.get_by_dw_id(4001).unwrap();
    world.get_mut(k4001).unwrap().attr_c2 |= 0x0001;
    assert_eq!(
        world.evaluate_visibility(k4001),
        VisibilityOutcome::ConservativeUnknown {
            reason:
                "unverified target counterpart provenance for team lookup (TODO(FEAT-11-06-51))",
        }
    );
    // Bypass concealment (`doing == Death`) to hit the unconditional `attr_c2 & 1` output gate.
    world.get_mut(k4001).unwrap().doing = NpcDoing::Death;
    assert!(!is_entity_concealed(&world, k4001));
    assert_eq!(
        world.evaluate_visibility(k4001),
        VisibilityOutcome::ConservativeUnknown {
            reason: "unverified target counterpart for attr_c2 & 1 local-only overhead gate",
        }
    );

    // `NpcKind::Kind11` skips overhead while permitting model.
    npc_normal(&mut dispatcher, &mut sync, &mut world, 2011, 11, 0, 6);
    let k2011 = world.get_by_dw_id(2011).unwrap();
    assert_eq!(world.get(k2011).unwrap().kind, NpcKind::Kind11);
    assert_eq!(
        world.evaluate_visibility(k2011),
        VisibilityOutcome::Decided(EntityVisibility {
            model: true,
            overhead: false,
        })
    );
}

#[test]
fn opaque_visual_hints_do_not_hide_entities() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    sync_world(&mut dispatcher, &mut sync, &mut world);
    player_normal(&mut dispatcher, &mut sync, &mut world, 1001, 0x0001, 2);
    npc_normal(&mut dispatcher, &mut sync, &mut world, 2001, 5, 0, 3);
    let k2001 = world.get_by_dw_id(2001).unwrap();

    // `0x25` hint = 1 (val8 = 0) updates stall_state without incrementing unhandled_subcommands
    // and leaves visibility BOTH.
    let before_unhandled = sync.stats.unhandled_subcommands;
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2001,
        (1 << 12) | (1 << 4),
        0,
        4,
    );
    assert_eq!(sync.stats.unhandled_subcommands, before_unhandled);
    assert_eq!(world.get(k2001).unwrap().doing_hint, 1);
    assert_eq!(world.get(k2001).unwrap().stall_state, 0);
    assert_eq!(
        world.evaluate_visibility(k2001),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );

    // `0x25` hint = 2 sets `aux_33dc` + `entity_flags |= 0x8000` and leaves visibility BOTH.
    npc_pos_min(
        &mut dispatcher,
        &mut sync,
        &mut world,
        2001,
        (2 << 12) | (7 << 8) | (1 << 4),
        0,
        5,
    );
    assert_eq!(world.get(k2001).unwrap().doing_hint, 2);
    assert_eq!(world.get(k2001).unwrap().aux_33dc, 7);
    assert_ne!(world.get(k2001).unwrap().entity_flags & 0x8000, 0);
    assert_eq!(
        world.evaluate_visibility(k2001),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );

    // `0x6d` min_flags leaves visibility BOTH.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcMinSync {
            id: 2001,
            life_percent: 85,
            dir: 12,
            flags: NpcMinFlags {
                bit14: true,
                bit15: true,
                value3: 2,
                flag2: 2,
                camp_raw: 1,
                bit28: true,
                bit29: true,
                bit30: true,
            },
        },
        6,
    );
    assert!(world.get(k2001).unwrap().min_flags.bit28);
    assert_eq!(
        world.evaluate_visibility(k2001),
        VisibilityOutcome::Decided(EntityVisibility::BOTH)
    );
}
