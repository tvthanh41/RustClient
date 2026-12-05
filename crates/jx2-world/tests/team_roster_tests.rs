#[allow(dead_code)]
mod relation_common;

use jx2_protocol::combat::S2cPlayerPkSync;
use jx2_protocol::dispatcher::{ProtocolDispatcher, ServerPacket};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::social::S2cTeamSync;
use jx2_protocol::{EncodePacket, PacketWriter};
use jx2_world::{
    LocalTeamState, NpcTemplateTable, RelationContext, RelationOutcome, RelationRaw,
    TeamMembership, TeamRosterAuthority, WorldState, WorldSyncHandler, MAX_TEAM_VITAL_STEP,
    NPC_FLAG_TEAM_CREATE_BLOCKED, NPC_FLAG_TEAM_LEADER_BIT, NPC_FLAG_TEAM_SNAPSHOT_BIT,
    RELATION_RAW_PLAYER_CAMP_ZERO, TEAM_MEMBER_EVENT_PAYLOAD_LEN, TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN,
    TEAM_SNAPSHOT_NAME_STRIDE,
};

use relation_common::npc_normal_packet_with_custom;

fn decode_wire<P: EncodePacket>(dispatcher: &mut ProtocolDispatcher, packet: &P) -> ServerPacket {
    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).expect("encode S2C");
    dispatcher
        .decode_s2c(writer.as_slice())
        .expect("decode S2C")
}

fn spawn_local_player(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    id: u32,
    name: &str,
    camp: u8,
    level: u8,
) {
    let pkt = decode_wire(
        dispatcher,
        &S2cPlayerNormalSync {
            player_id: id,
            sex: RoleSex::Male as u8,
            figure: 0,
            level,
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
            mana: 100,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 100 * 32,
            map_y: 100 * 32,
            state_flags: 0,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: name.to_owned(),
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
    );
    sync.handle_packet(world, &pkt, 1);
}

fn write_fixed_tcvn3(buf: &mut [u8], text: &str) {
    buf.fill(0);
    let encoded = jx2_data::utf8_to_tcvn3(text);
    let copy_len = encoded.len().min(buf.len().saturating_sub(1));
    buf[..copy_len].copy_from_slice(&encoded[..copy_len]);
}

fn team_add_payload(
    member_id: u32,
    online: bool,
    camp: u8,
    attr: u8,
    route: u8,
    name: &str,
) -> Vec<u8> {
    let mut payload = vec![0u8; TEAM_MEMBER_EVENT_PAYLOAD_LEN];
    payload[0..4].copy_from_slice(&member_id.to_le_bytes());
    payload[4] = u8::from(online);
    payload[5] = camp;
    payload[6] = attr;
    payload[7] = route;
    write_fixed_tcvn3(&mut payload[8..40], name);
    payload
}

#[test]
fn sub2_create_team_guards_local_name_and_flags() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    const ID_A: u32 = 1001;
    const ID_B: u32 = 1002;
    spawn_local_player(
        &mut dispatcher,
        &mut sync,
        &mut world,
        ID_A,
        "Đội Trưởng",
        2,
        75,
    );
    let key_a = world.get_by_dw_id(ID_A).expect("A spawned");

    // 1. Blocked by NPC_FLAG_TEAM_CREATE_BLOCKED -> stays inactive & Authoritative.
    world.get_mut(key_a).expect("A").entity_flags |= NPC_FLAG_TEAM_CREATE_BLOCKED;
    let pkt_create = decode_wire(&mut dispatcher, &S2cTeamSync::new(2, Vec::new()));
    sync.handle_packet(&mut world, &pkt_create, 2);
    assert!(!world.local_team_state().is_active());
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );
    world.get_mut(key_a).expect("A").entity_flags &= !NPC_FLAG_TEAM_CREATE_BLOCKED;

    // 2. Blocked by enmity_state != 0 -> stays inactive & Authoritative.
    let mut enmity_payload = vec![0u8; 5];
    enmity_payload[0] = 1;
    enmity_payload[1..5].copy_from_slice(&ID_B.to_le_bytes());
    let pkt_enmity = decode_wire(&mut dispatcher, &S2cPlayerPkSync::new(3, enmity_payload));
    sync.handle_packet(&mut world, &pkt_enmity, 3);
    sync.handle_packet(&mut world, &pkt_create, 4);
    assert!(!world.local_team_state().is_active());
    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );

    // 3. Clear enmity -> sub 2 succeeds authoritatively, populates slot 0 & sets 0x2000 + 0x800.
    let pkt_clear_pk = decode_wire(&mut dispatcher, &S2cPlayerPkSync::new(4, vec![0; 5]));
    sync.handle_packet(&mut world, &pkt_clear_pk, 5);
    sync.handle_packet(&mut world, &pkt_create, 6);

    assert_eq!(
        world.local_team_state().authority(),
        TeamRosterAuthority::Authoritative
    );
    assert!(world.local_team_state().is_active());
    assert_eq!(world.local_team_state().leader_id(), Some(ID_A));
    assert_ne!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_SNAPSHOT_BIT,
        0
    );
    assert_ne!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_LEADER_BIT,
        0
    );
    if let LocalTeamState::Owned { slots, .. } = world.local_team_state() {
        assert_eq!(slots[0].dw_id, ID_A);
        assert!(slots[0].occupied);
        assert_eq!(slots[0].name, "Đội Trưởng");
        assert!(slots[0].online);
        assert_eq!(slots[0].camp, 2);
        assert_eq!(slots[0].attr, 75);
        assert_eq!(slots[0].route, 0);
        assert_eq!(slots[0].blood_step, MAX_TEAM_VITAL_STEP);
        assert_eq!(slots[0].mana_step, MAX_TEAM_VITAL_STEP);
    } else {
        panic!("expected Owned local_team_state");
    }

    // 4. Add member via sub 0 -> lands in highest empty slot (7), updates loot via sub 12,
    //    positions via sub 11, attrs via sub 13, and transfers leader via sub 10 (clears 0x800).
    let pkt_add_b = decode_wire(
        &mut dispatcher,
        &S2cTeamSync::new(0, team_add_payload(ID_B, true, 3, 68, 14, "Hiệp Khách")),
    );
    sync.handle_packet(&mut world, &pkt_add_b, 7);
    if let LocalTeamState::Owned { slots, .. } = world.local_team_state() {
        assert_eq!(slots[7].blood_step, MAX_TEAM_VITAL_STEP);
        assert_eq!(slots[7].mana_step, MAX_TEAM_VITAL_STEP);
    } else {
        panic!("expected Owned local_team_state");
    }

    let pkt_loot = decode_wire(&mut dispatcher, &S2cTeamSync::new(12, vec![2]));
    sync.handle_packet(&mut world, &pkt_loot, 8);
    assert_eq!(world.local_team_state().loot_mode(), 2);

    let mut pos_payload = Vec::new();
    pos_payload.extend_from_slice(&2u32.to_le_bytes());
    pos_payload.extend_from_slice(&ID_A.to_le_bytes());
    pos_payload.push(0x7f);
    pos_payload.extend_from_slice(&150u16.to_le_bytes());
    pos_payload.extend_from_slice(&1024u16.to_le_bytes());
    pos_payload.extend_from_slice(&2048u16.to_le_bytes());
    pos_payload.extend_from_slice(&ID_B.to_le_bytes());
    pos_payload.push(0x11);
    pos_payload.extend_from_slice(&250u16.to_le_bytes());
    pos_payload.extend_from_slice(&1100u16.to_le_bytes());
    pos_payload.extend_from_slice(&2200u16.to_le_bytes());
    let pkt_pos = decode_wire(&mut dispatcher, &S2cTeamSync::new(11, pos_payload));
    sync.handle_packet(&mut world, &pkt_pos, 9);

    let mut attr_payload = [ID_B.to_le_bytes().as_slice(), &[1, 4, 82, 15]].concat();
    attr_payload.extend_from_slice(b"Ignored\0");
    let pkt_attr = decode_wire(&mut dispatcher, &S2cTeamSync::new(13, attr_payload));
    sync.handle_packet(&mut world, &pkt_attr, 10);

    // Non-roster notice/prompt subtypes 4, 6, 7, 8, 9 must leave roster untouched.
    for (i, (sub, payload)) in [
        (4u8, vec![0u8; 40]),
        (6u8, b"Leader\0".to_vec()),
        (7u8, vec![0u8; 9]),
        (8u8, vec![0u8; 9]),
        (9u8, vec![0u8; 9]),
    ]
    .into_iter()
    .enumerate()
    {
        let pkt = decode_wire(&mut dispatcher, &S2cTeamSync::new(sub, payload));
        sync.handle_packet(&mut world, &pkt, 11 + i as u64);
    }

    if let LocalTeamState::Owned {
        slots, loot_mode, ..
    } = world.local_team_state()
    {
        assert_eq!(*loot_mode, 2);
        assert_eq!(slots[0].blood_step, 7);
        assert_eq!(slots[0].mana_step, 15);
        assert_eq!(slots[0].map_id, 150);
        assert_eq!(slots[0].pos_x, 1024);
        assert_eq!(slots[0].pos_y, 2048);
        assert_eq!(slots[7].dw_id, ID_B);
        assert!(slots[7].occupied);
        assert_eq!(slots[7].name, "Hiệp Khách");
        assert!(slots[7].online);
        assert_eq!(slots[7].camp, 4);
        assert_eq!(slots[7].attr, 82);
        assert_eq!(slots[7].route, 15);
        assert_eq!(slots[7].blood_step, 1);
        assert_eq!(slots[7].mana_step, 1);
        assert_eq!(slots[7].map_id, 250);
        assert_eq!(slots[7].pos_x, 1100);
        assert_eq!(slots[7].pos_y, 2200);
    } else {
        panic!("expected Owned local_team_state");
    }

    // Transfer leader to B -> clears 0x800 on local A; transfer back -> sets 0x800 on A.
    let mut xfer_b = vec![0u8; 8];
    xfer_b[0..4].copy_from_slice(&ID_B.to_le_bytes());
    let pkt_xfer_b = decode_wire(&mut dispatcher, &S2cTeamSync::new(10, xfer_b));
    sync.handle_packet(&mut world, &pkt_xfer_b, 16);
    assert_eq!(world.local_team_state().leader_id(), Some(ID_B));
    assert_eq!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_LEADER_BIT,
        0
    );

    let mut xfer_a = vec![0u8; 8];
    xfer_a[0..4].copy_from_slice(&ID_A.to_le_bytes());
    let pkt_xfer_a = decode_wire(&mut dispatcher, &S2cTeamSync::new(10, xfer_a));
    sync.handle_packet(&mut world, &pkt_xfer_a, 17);
    assert_eq!(world.local_team_state().leader_id(), Some(ID_A));
    assert_ne!(
        world.get(key_a).expect("A").entity_flags & NPC_FLAG_TEAM_LEADER_BIT,
        0
    );

    // 5. Sub 3 disband clears metadata, loot_mode, 0x2000, and 0x800.
    let pkt_disband = decode_wire(&mut dispatcher, &S2cTeamSync::new(3, Vec::new()));
    sync.handle_packet(&mut world, &pkt_disband, 18);
    assert!(!world.local_team_state().is_active());
    assert_eq!(world.local_team_state().loot_mode(), 0);
    assert_eq!(
        world.get(key_a).expect("A").entity_flags
            & (NPC_FLAG_TEAM_SNAPSHOT_BIT | NPC_FLAG_TEAM_LEADER_BIT),
        0
    );
    if let LocalTeamState::Owned { slots, .. } = world.local_team_state() {
        assert!(slots.iter().all(|s| !s.occupied
            && s.name.is_empty()
            && s.blood_step == 0
            && s.mana_step == 0
            && s.map_id == 0));
    } else {
        panic!("expected Owned local_team_state");
    }
}

#[test]
fn sub5_snapshot_populates_rich_roster_and_preserves_get_relation() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    const ID_A: u32 = 2001;
    const ID_B: u32 = 2002;
    spawn_local_player(
        &mut dispatcher,
        &mut sync,
        &mut world,
        ID_A,
        "Minh Giáo",
        1,
        90,
    );
    let pkt_b = npc_normal_packet_with_custom(ID_B, 5, 2, 0, 0, [0; 5], 0, 222);
    sync.handle_packet(&mut world, &pkt_b, 2);

    let key_a = world.get_by_dw_id(ID_A).expect("A");
    let key_b = world.get_by_dw_id(ID_B).expect("B");

    let mut snap = vec![0u8; TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + 2 * TEAM_SNAPSHOT_NAME_STRIDE];
    snap[0..4].copy_from_slice(&ID_A.to_le_bytes());
    snap[4..8].copy_from_slice(&2u32.to_le_bytes());
    snap[8] = 3;
    snap[9..13].copy_from_slice(&ID_A.to_le_bytes());
    snap[13..17].copy_from_slice(&ID_B.to_le_bytes());
    snap[41] = 1;
    snap[42] = 0;
    snap[49] = 1;
    snap[50] = 2;
    snap[57] = 90;
    snap[58] = 85;
    snap[65] = 10;
    snap[66] = 12;
    write_fixed_tcvn3(&mut snap[73..94], "Minh Giáo");
    write_fixed_tcvn3(&mut snap[94..115], "Thiếu Lâm");

    let pkt_snap = decode_wire(&mut dispatcher, &S2cTeamSync::new(5, snap));
    sync.handle_packet(&mut world, &pkt_snap, 3);

    assert_eq!(world.local_team_membership(ID_B), TeamMembership::Member);
    assert_eq!(world.local_team_state().loot_mode(), 3);
    if let LocalTeamState::Owned { slots, .. } = world.local_team_state() {
        assert_eq!(slots[0].name, "Minh Giáo");
        assert!(slots[0].online);
        assert_eq!(slots[0].route, 10);
        assert_eq!(slots[0].blood_step, MAX_TEAM_VITAL_STEP);
        assert_eq!(slots[0].mana_step, MAX_TEAM_VITAL_STEP);
        assert_eq!(slots[1].name, "Thiếu Lâm");
        assert!(!slots[1].online);
        assert_eq!(slots[1].camp, 2);
        assert_eq!(slots[1].attr, 85);
        assert_eq!(slots[1].route, 12);
        assert_eq!(slots[1].blood_step, MAX_TEAM_VITAL_STEP);
        assert_eq!(slots[1].mana_step, MAX_TEAM_VITAL_STEP);
    } else {
        panic!("expected Owned local_team_state");
    }

    let ctx_row3 = RelationContext::without_peace().with_team_shortcut(true);
    assert_eq!(
        world.evaluate_relation(Some(key_a), Some(key_b), &ctx_row3),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO))
    );

    // Sub 1 removing self clears all slots, loot_mode, and 0x2000/0x800 flags.
    let pkt_rem_self = decode_wire(
        &mut dispatcher,
        &S2cTeamSync::new(1, team_add_payload(ID_A, true, 1, 90, 10, "Minh Giáo")),
    );
    sync.handle_packet(&mut world, &pkt_rem_self, 4);
    assert!(!world.local_team_state().is_active());
    assert_eq!(world.local_team_state().loot_mode(), 0);
    assert_eq!(world.local_team_membership(ID_B), TeamMembership::NotMember);
    assert_eq!(
        world.get(key_a).expect("A").entity_flags
            & (NPC_FLAG_TEAM_SNAPSHOT_BIT | NPC_FLAG_TEAM_LEADER_BIT),
        0
    );
}
