use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sTeamCmd, ClientPacket, PacketWriter, ProtocolDispatcher, S2cPlayerPkSync, S2cSyncWorld,
    S2cTeamSync, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_social::{
    NearbyPlayerView, PartyActionError, PartyActionRequest, PartyNoticeKind, PartyRoleState,
    DEFAULT_PARTY_PROMPT_TTL_MS,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    NpcKind, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE, NPC_FLAG_TEAM_CREATE_BLOCKED,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn new_session() -> GameSession {
    let sim = WorldSimulation::new(real_vfs()).expect("world simulation init");
    GameSession::new(sim)
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn encode_c2s(cmd: C2sTeamCmd) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_c2s(&ClientPacket::Team(cmd))
        .expect("C2S packet must encode cleanly")
        .to_vec()
}

fn send_player_normal_sync_with_flags(
    session: &mut GameSession,
    player_id: u32,
    name: &str,
    state_flags: u16,
) {
    let frame = encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
        S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 2,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 0,
            life: 100,
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: name.to_string(),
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
    )));
    assert!(session.feed_network_frame(&frame));
}

fn send_player_normal_sync(session: &mut GameSession, player_id: u32, name: &str) {
    send_player_normal_sync_with_flags(session, player_id, name, 0x0001);
}

fn bind_local_player_with_flags(
    session: &mut GameSession,
    player_id: u32,
    name: &str,
    state_flags: u16,
) {
    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    }));
    assert!(session.feed_network_frame(&sync_world));
    send_player_normal_sync_with_flags(session, player_id, name, state_flags);
    let _ = session.drain_outbound_packets();
}

fn bind_local_player(session: &mut GameSession, player_id: u32, name: &str) {
    bind_local_player_with_flags(session, player_id, name, 0x0001);
}

fn feed_team_sync(session: &mut GameSession, sub_cmd: u8, payload: Vec<u8>) {
    let frame = encode_s2c(&ServerPacket::TeamSync(S2cTeamSync::new(sub_cmd, payload)));
    assert!(session.feed_network_frame(&frame));
}

fn write_fixed_cstr(writer: &mut PacketWriter, s: &str, len: usize) {
    let mut buf = vec![0u8; len];
    let bytes = s.as_bytes();
    let copy_len = bytes.len().min(len.saturating_sub(1));
    buf[..copy_len].copy_from_slice(&bytes[..copy_len]);
    writer.write_bytes(&buf);
}

fn payload_member_event(
    dw_id: u32,
    online: bool,
    camp: u8,
    attr: u8,
    route: u8,
    name: &str,
) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(dw_id);
    w.write_u8(u8::from(online));
    w.write_u8(camp);
    w.write_u8(attr);
    w.write_u8(route);
    write_fixed_cstr(&mut w, name, 32);
    w.into_bytes_mut().to_vec()
}

fn payload_id_name(dw_id: u32, name: &str) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(dw_id);
    w.write_bytes(&[0u8; 4]);
    write_fixed_cstr(&mut w, name, name.len() + 1);
    w.into_bytes_mut().to_vec()
}

fn payload_joined_notice(leader_name: &str) -> Vec<u8> {
    let mut w = PacketWriter::new();
    write_fixed_cstr(&mut w, leader_name, leader_name.len() + 1);
    w.into_bytes_mut().to_vec()
}

fn payload_member_pos(entries: &[(u32, u16, u16, u16)]) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(entries.len() as u32);
    for &(dw_id, map_id, pos_x, pos_y) in entries {
        w.write_u32_le(dw_id);
        w.write_u8(0);
        w.write_u16_le(map_id);
        w.write_u16_le(pos_x);
        w.write_u16_le(pos_y);
    }
    w.into_bytes_mut().to_vec()
}

fn payload_member_attr(
    dw_id: u32,
    online: bool,
    camp: u8,
    attr: u8,
    route: u8,
    name: &str,
) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(dw_id);
    w.write_u8(u8::from(online));
    w.write_u8(camp);
    w.write_u8(attr);
    w.write_u8(route);
    write_fixed_cstr(&mut w, name, name.len() + 1);
    w.into_bytes_mut().to_vec()
}

fn payload_full_snapshot(leader_id: u32, loot_mode: u8, members: &[(u32, &str)]) -> Vec<u8> {
    assert!((1..=8).contains(&members.len()));
    let mut w = PacketWriter::new();
    w.write_u32_le(leader_id);
    w.write_u32_le(members.len() as u32);
    w.write_u8(loot_mode);

    let mut ids = [0u32; 8];
    let mut online = [0u8; 8];
    let mut camp = [0u8; 8];
    let mut attr = [0u8; 8];
    let mut route = [0u8; 8];
    for (idx, (dw_id, _)) in members.iter().enumerate() {
        ids[idx] = *dw_id;
        online[idx] = 1;
        camp[idx] = 1;
        attr[idx] = 2;
        route[idx] = 3;
    }
    for id in ids {
        w.write_u32_le(id);
    }
    w.write_bytes(&online);
    w.write_bytes(&camp);
    w.write_bytes(&attr);
    w.write_bytes(&route);
    for (_, name) in members {
        write_fixed_cstr(&mut w, name, 21);
    }
    w.into_bytes_mut().to_vec()
}

fn spawn_aoi_player(session: &mut GameSession, dw_id: u32, name: &str) {
    let local_key = session.sim.world.local_player.expect("local player");
    let mut entity = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .clone();
    entity.dw_id = dw_id;
    entity.kind = NpcKind::Player;
    entity.name = name.to_owned();
    session
        .sim
        .world
        .spawn_entity(entity)
        .expect("spawn AOI player");
}

#[test]
fn party_view_projects_sub2_sub5_sub0_sub1_sub3_and_aoi_name_fallback() {
    let mut session = new_session();
    assert_eq!(session.party_view().role, PartyRoleState::Unavailable);

    bind_local_player(&mut session, 1001, "Hero");
    spawn_aoi_player(&mut session, 2002, "AllyAoi");
    let closed = session.party_view();
    assert_eq!(closed.role, PartyRoleState::Closed);
    assert!(closed.members.is_empty());
    assert_eq!(
        closed.nearby_players,
        vec![NearbyPlayerView {
            dw_id: 2002,
            name: "AllyAoi".to_owned(),
        }]
    );

    // sub 2: CreateTeam
    feed_team_sync(&mut session, 2, Vec::new());
    let created = session.party_view();
    assert_eq!(created.role, PartyRoleState::Leader);
    assert_eq!(created.leader_id, 1001);
    assert_eq!(created.members.len(), 1);
    assert_eq!(created.members[0].dw_id, 1001);
    assert_eq!(created.members[0].name, "Hero");
    assert!(created.members[0].is_leader);

    // sub 0: AddMember 3003 with wire name (occupies slot 7), then 2002 with empty wire name
    // (occupies slot 6, testing AOI fallback). "#4004" fallback is tested via FullSnapshot below.
    feed_team_sync(
        &mut session,
        0,
        payload_member_event(3003, false, 1, 2, 3, "Three"),
    );
    feed_team_sync(
        &mut session,
        0,
        payload_member_event(2002, true, 1, 2, 3, ""),
    );
    let with_members = session.party_view();
    assert_eq!(with_members.members.len(), 3);
    assert!(with_members
        .members
        .iter()
        .any(|m| m.dw_id == 2002 && m.name == "AllyAoi" && m.online));
    assert!(with_members
        .members
        .iter()
        .any(|m| m.dw_id == 3003 && m.name == "Three" && !m.online));

    // sub 12 & sub 10: LootModeSync + LeaderChanged
    feed_team_sync(&mut session, 12, vec![2]);
    feed_team_sync(&mut session, 10, payload_id_name(2002, "AllyAoi"));
    let transferred = session.party_view();
    assert_eq!(transferred.loot_mode, 2);
    assert_eq!(transferred.role, PartyRoleState::Member);
    assert_eq!(transferred.leader_id, 2002);

    // sub 1: RemoveMember (3003)
    feed_team_sync(
        &mut session,
        1,
        payload_member_event(3003, false, 0, 0, 0, "Three"),
    );
    let after_remove = session.party_view();
    assert_eq!(after_remove.members.len(), 2);
    assert!(after_remove.members.iter().all(|m| m.dw_id != 3003));

    // sub 3: DisbandTeam
    feed_team_sync(&mut session, 3, Vec::new());
    let disbanded = session.party_view();
    assert_eq!(disbanded.role, PartyRoleState::Closed);
    assert!(disbanded.members.is_empty());
    assert_eq!(disbanded.leader_id, 0);

    // sub 5: FullSnapshot (including empty wire name "#4004" fallback)
    feed_team_sync(
        &mut session,
        5,
        payload_full_snapshot(2002, 3, &[(2002, "LeaderTwo"), (1001, "Hero"), (4004, "")]),
    );
    let snap = session.party_view();
    assert_eq!(snap.role, PartyRoleState::Member);
    assert_eq!(snap.leader_id, 2002);
    assert_eq!(snap.loot_mode, 3);
    assert_eq!(snap.members.len(), 3);
    assert_eq!(snap.members[0].name, "LeaderTwo");
    assert!(snap.members[0].is_leader);
    assert_eq!(snap.members[1].name, "Hero");
    assert!(!snap.members[1].is_leader);
    assert_eq!(snap.members[2].name, "#4004");
}

#[test]
fn party_prompts_and_rejection_notices_update_and_reset_on_role_switch() {
    let mut session = new_session();
    bind_local_player(&mut session, 1001, "Hero");

    // sub 4: InviteReceived (deduplicated by dw_id)
    feed_team_sync(
        &mut session,
        4,
        payload_member_event(2002, true, 0, 0, 0, "Inviter"),
    );
    feed_team_sync(
        &mut session,
        4,
        payload_member_event(2002, true, 0, 0, 0, "InviterUpdated"),
    );
    let view = session.party_view();
    assert_eq!(view.pending_invites.len(), 1);
    assert_eq!(view.pending_invites[0].dw_id, 2002);
    assert_eq!(view.pending_invites[0].name, "InviterUpdated");

    // Consume invite via ReplyInvite
    session
        .request_party_action(PartyActionRequest::ReplyInvite {
            inviter_dw_id: 2002,
            accept: false,
        })
        .expect("reply invite");
    assert!(session.party_view().pending_invites.is_empty());
    let _ = session.drain_outbound_packets();

    // sub 7: ApplyReceived requires local player to be leader (ignored when Closed)
    feed_team_sync(&mut session, 7, payload_id_name(3003, "Applicant"));
    assert!(session.party_view().pending_applies.is_empty());

    // Become leader via sub 2, then receive sub 7 and consume via ReplyApply
    feed_team_sync(&mut session, 2, Vec::new());
    feed_team_sync(&mut session, 7, payload_id_name(3003, "Applicant"));
    let view = session.party_view();
    assert_eq!(view.pending_applies.len(), 1);
    assert_eq!(view.pending_applies[0].dw_id, 3003);
    assert_eq!(view.pending_applies[0].name, "Applicant");
    session
        .request_party_action(PartyActionRequest::ReplyApply {
            applicant_dw_id: 3003,
            accept: false,
        })
        .expect("reply apply");
    assert!(session.party_view().pending_applies.is_empty());
    let _ = session.drain_outbound_packets();

    // sub 8 & sub 9: Rejection notices
    feed_team_sync(&mut session, 8, payload_id_name(4004, "TargetA"));
    let notice_a = session.party_view().last_notice.expect("notice A");
    assert_eq!(notice_a.kind, PartyNoticeKind::ApplyRejected);
    assert!(notice_a.text.contains("TargetA"));

    feed_team_sync(&mut session, 9, payload_id_name(5005, "TargetB"));
    let notice_b = session.party_view().last_notice.expect("notice B");
    assert_eq!(notice_b.kind, PartyNoticeKind::InviteRejected);
    assert!(notice_b.text.contains("TargetB"));

    // Toggle flags before role switch
    session
        .request_party_action(PartyActionRequest::SetRejectInvite { reject: true })
        .expect("set reject");
    session
        .request_party_action(PartyActionRequest::SetTeamFlag0x40 { enabled: true })
        .expect("set flag 0x40");
    assert!(session.party_view().reject_invites);
    assert!(session.party_view().team_flag_0x40);

    // Role switch resets transient prompts/notices/toggles
    send_player_normal_sync(&mut session, 9999, "SecondRole");
    let reset_view = session.party_view();
    assert!(reset_view.pending_invites.is_empty());
    assert!(reset_view.pending_applies.is_empty());
    assert!(reset_view.last_notice.is_none());
    assert!(!reset_view.reject_invites);
    assert!(!reset_view.team_flag_0x40);
}

#[test]
fn request_party_action_emits_exact_c2s_0x2a_bytes_for_all_valid_actions() {
    let mut session = new_session();
    bind_local_player(&mut session, 1001, "Hero");

    let closed_cases: [(PartyActionRequest, [u8; 10]); 5] = [
        (
            PartyActionRequest::SetRejectInvite { reject: true },
            [0x2a, 11, 0, 0, 0, 0, 1, 0, 0, 0],
        ),
        (
            PartyActionRequest::SetTeamFlag0x40 { enabled: true },
            [0x2a, 12, 0, 0, 0, 0, 1, 0, 0, 0],
        ),
        (
            PartyActionRequest::ApplyJoin { leader_dw_id: 2002 },
            [0x2a, 4, 0xd2, 0x07, 0, 0, 0, 0, 0, 0],
        ),
        (
            PartyActionRequest::ReplyInvite {
                inviter_dw_id: 2002,
                accept: true,
            },
            [0x2a, 6, 0xd2, 0x07, 0, 0, 1, 0, 0, 0],
        ),
        (
            PartyActionRequest::CreateTeam,
            [0x2a, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
    ];

    for (req, expected_wire) in closed_cases {
        let before = session.party_view();
        let cmd = session
            .request_party_action(req)
            .unwrap_or_else(|e| panic!("action {req:?} failed: {e:?}"));
        let after = session.party_view();
        assert_eq!(after.role, before.role);
        assert_eq!(after.leader_id, before.leader_id);
        assert_eq!(after.loot_mode, before.loot_mode);
        assert_eq!(after.members, before.members);

        let out = session.drain_outbound_packets();
        assert_eq!(out.len(), 1);
        let ClientPacket::Team(queued) = out[0] else {
            panic!("expected ClientPacket::Team");
        };
        assert_eq!(queued, cmd);
        assert_eq!(encode_c2s(queued), expected_wire);
    }

    // Become leader via S2C 0x39 sub 2 and add member 2002 via sub 0
    feed_team_sync(&mut session, 2, Vec::new());
    feed_team_sync(
        &mut session,
        0,
        payload_member_event(2002, true, 1, 2, 3, "Ally"),
    );

    let leader_cases: [(PartyActionRequest, [u8; 10]); 7] = [
        (
            PartyActionRequest::InvitePlayer { target_dw_id: 3003 },
            [0x2a, 3, 0xbb, 0x0b, 0, 0, 0, 0, 0, 0],
        ),
        (
            PartyActionRequest::ReplyApply {
                applicant_dw_id: 3003,
                accept: true,
            },
            [0x2a, 7, 0xbb, 0x0b, 0, 0, 1, 0, 0, 0],
        ),
        (
            PartyActionRequest::SetLootMode { mode: 2 },
            [0x2a, 10, 0, 0, 0, 0, 2, 0, 0, 0],
        ),
        (
            PartyActionRequest::KickMember { member_dw_id: 2002 },
            [0x2a, 8, 0xd2, 0x07, 0, 0, 0, 0, 0, 0],
        ),
        (
            PartyActionRequest::TransferLeader { member_dw_id: 2002 },
            [0x2a, 9, 0xd2, 0x07, 0, 0, 0, 0, 0, 0],
        ),
        (
            PartyActionRequest::LeaveTeam,
            [0x2a, 5, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
        (
            PartyActionRequest::DismissTeam,
            [0x2a, 2, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
    ];

    for (req, expected_wire) in leader_cases {
        let before = session.party_view();
        let cmd = session
            .request_party_action(req)
            .unwrap_or_else(|e| panic!("action {req:?} failed: {e:?}"));
        let after = session.party_view();
        assert_eq!(after.role, before.role);
        assert_eq!(after.leader_id, before.leader_id);
        assert_eq!(after.loot_mode, before.loot_mode);
        assert_eq!(after.members, before.members);

        let out = session.drain_outbound_packets();
        assert_eq!(out.len(), 1);
        let ClientPacket::Team(queued) = out[0] else {
            panic!("expected ClientPacket::Team");
        };
        assert_eq!(queued, cmd);
        assert_eq!(encode_c2s(queued), expected_wire);
    }
    let _: fn(C2sTeamCmd) -> Vec<u8> = encode_c2s;
}

#[test]
fn request_party_action_guards_reject_with_zero_outbound_packets() {
    let mut session = new_session();

    // Unbound local player -> RosterUnavailable
    assert_eq!(
        session.request_party_action(PartyActionRequest::CreateTeam),
        Err(PartyActionError::RosterUnavailable)
    );
    assert!(session.drain_outbound_packets().is_empty());

    bind_local_player(&mut session, 1001, "Hero");

    // Closed state guards
    for req in [
        PartyActionRequest::DismissTeam,
        PartyActionRequest::InvitePlayer { target_dw_id: 2002 },
        PartyActionRequest::ReplyApply {
            applicant_dw_id: 3003,
            accept: true,
        },
        PartyActionRequest::KickMember { member_dw_id: 2002 },
        PartyActionRequest::TransferLeader { member_dw_id: 2002 },
        PartyActionRequest::SetLootMode { mode: 1 },
    ] {
        assert_eq!(
            session.request_party_action(req),
            Err(PartyActionError::NotLeader)
        );
    }
    assert_eq!(
        session.request_party_action(PartyActionRequest::LeaveTeam),
        Err(PartyActionError::NotInParty)
    );
    assert_eq!(
        session.request_party_action(PartyActionRequest::ApplyJoin { leader_dw_id: 1001 }),
        Err(PartyActionError::InvalidTarget)
    );
    assert!(session.drain_outbound_packets().is_empty());

    // NPC_FLAG_TEAM_CREATE_BLOCKED -> CreateBlocked
    let local_key = session.sim.world.local_player.expect("local player");
    session
        .sim
        .world
        .get_mut(local_key)
        .expect("local entity")
        .entity_flags |= NPC_FLAG_TEAM_CREATE_BLOCKED;
    assert_eq!(
        session.request_party_action(PartyActionRequest::CreateTeam),
        Err(PartyActionError::CreateBlocked)
    );
    session
        .sim
        .world
        .get_mut(local_key)
        .expect("local entity")
        .entity_flags &= !NPC_FLAG_TEAM_CREATE_BLOCKED;

    // Enmity active -> CreateBlocked
    let mut pk_payload = PacketWriter::new();
    pk_payload.write_u32_le(2);
    pk_payload.write_u32_le(9001);
    let pk_frame = encode_s2c(&ServerPacket::PlayerPkSync(S2cPlayerPkSync {
        sub_cmd: 3,
        payload: pk_payload.into_bytes_mut().to_vec(),
    }));
    assert!(session.feed_network_frame(&pk_frame));
    assert_eq!(
        session.request_party_action(PartyActionRequest::CreateTeam),
        Err(PartyActionError::CreateBlocked)
    );
    assert!(session.drain_outbound_packets().is_empty());

    // Clear enmity via S2C 0x3A sub 4 (5-byte payload: mode + u32 target) and create party
    let clear_pk_frame = encode_s2c(&ServerPacket::PlayerPkSync(S2cPlayerPkSync {
        sub_cmd: 4,
        payload: vec![0, 0, 0, 0, 0],
    }));
    assert!(session.feed_network_frame(&clear_pk_frame));
    feed_team_sync(&mut session, 2, Vec::new());

    // Leader guards
    assert_eq!(
        session.request_party_action(PartyActionRequest::CreateTeam),
        Err(PartyActionError::CreateBlocked)
    );
    assert_eq!(
        session.request_party_action(PartyActionRequest::ApplyJoin { leader_dw_id: 2002 }),
        Err(PartyActionError::AlreadyInParty)
    );
    assert_eq!(
        session.request_party_action(PartyActionRequest::ReplyInvite {
            inviter_dw_id: 2002,
            accept: true,
        }),
        Err(PartyActionError::AlreadyInParty)
    );
    assert_eq!(
        session.request_party_action(PartyActionRequest::KickMember { member_dw_id: 1001 }),
        Err(PartyActionError::InvalidTarget)
    );
    assert_eq!(
        session.request_party_action(PartyActionRequest::TransferLeader { member_dw_id: 1001 }),
        Err(PartyActionError::InvalidTarget)
    );
    assert_eq!(
        session.request_party_action(PartyActionRequest::KickMember { member_dw_id: 9999 }),
        Err(PartyActionError::InvalidTarget)
    );
    assert_eq!(
        session.request_party_action(PartyActionRequest::TransferLeader { member_dw_id: 9999 }),
        Err(PartyActionError::InvalidTarget)
    );
    assert_eq!(
        session.request_party_action(PartyActionRequest::SetLootMode { mode: 4 }),
        Err(PartyActionError::InvalidLootMode)
    );
    assert!(session.drain_outbound_packets().is_empty());

    // Non-leader member guards
    feed_team_sync(
        &mut session,
        0,
        payload_member_event(2002, true, 1, 2, 3, "Ally"),
    );
    feed_team_sync(&mut session, 10, payload_id_name(2002, "Ally"));
    assert_eq!(
        session.request_party_action(PartyActionRequest::DismissTeam),
        Err(PartyActionError::NotLeader)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn bound_player_with_unavailable_roster_reports_unavailable_and_rejects_actions() {
    let mut session = new_session();
    bind_local_player(&mut session, 1001, "Hero");

    // Detach local player counterpart, downgrade retained Owned roster via sub 0, then rebind same ID.
    session.sim.world.unbind_local_player_counterpart(false);
    feed_team_sync(
        &mut session,
        0,
        payload_member_event(2002, true, 1, 2, 3, "Ally"),
    );
    send_player_normal_sync(&mut session, 1001, "Hero");

    assert_eq!(session.party_view().role, PartyRoleState::Unavailable);
    assert_eq!(
        session.request_party_action(PartyActionRequest::CreateTeam),
        Err(PartyActionError::RosterUnavailable)
    );
    assert_eq!(
        session.request_party_action(PartyActionRequest::LeaveTeam),
        Err(PartyActionError::RosterUnavailable)
    );
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn pending_applies_clear_on_add_remove_and_leader_transfer_and_leader_removal_closes() {
    let mut session = new_session();
    bind_local_player(&mut session, 1001, "Hero");

    // Create party as leader 1001, receive apply from 3003 and 4004.
    feed_team_sync(&mut session, 2, Vec::new());
    feed_team_sync(&mut session, 7, payload_id_name(3003, "AppThree"));
    feed_team_sync(&mut session, 7, payload_id_name(4004, "AppFour"));
    assert_eq!(session.party_view().pending_applies.len(), 2);

    // sub 0 AddMember consumes matching applicant 3003 (leaving 4004).
    feed_team_sync(
        &mut session,
        0,
        payload_member_event(3003, true, 1, 2, 3, "AppThree"),
    );
    let view = session.party_view();
    assert_eq!(view.pending_applies.len(), 1);
    assert_eq!(view.pending_applies[0].dw_id, 4004);

    // sub 10 LeaderChanged away from local player clears remaining pending_applies.
    feed_team_sync(&mut session, 10, payload_id_name(3003, "AppThree"));
    assert_eq!(session.party_view().role, PartyRoleState::Member);
    assert!(session.party_view().pending_applies.is_empty());

    // Transfer back to 1001, queue apply 5005, verify sub 1 for other member keeps it,
    // then sub 1 for local player 1001 clears pending_applies and closes party.
    feed_team_sync(&mut session, 10, payload_id_name(1001, "Hero"));
    feed_team_sync(&mut session, 7, payload_id_name(5005, "AppFive"));
    feed_team_sync(
        &mut session,
        1,
        payload_member_event(9999, false, 0, 0, 0, "NonMember"),
    );
    assert_eq!(session.party_view().pending_applies.len(), 1);
    feed_team_sync(
        &mut session,
        1,
        payload_member_event(1001, false, 0, 0, 0, "Hero"),
    );
    let after_self_remove = session.party_view();
    assert_eq!(after_self_remove.role, PartyRoleState::Closed);
    assert!(after_self_remove.pending_applies.is_empty());

    // Member 1001 in party led by 2002: sub 1 removing leader 2002 yields Closed with leader_id 0.
    feed_team_sync(
        &mut session,
        5,
        payload_full_snapshot(2002, 1, &[(2002, "LeaderTwo"), (1001, "Hero")]),
    );
    assert_eq!(session.party_view().role, PartyRoleState::Member);
    feed_team_sync(
        &mut session,
        1,
        payload_member_event(2002, false, 0, 0, 0, "LeaderTwo"),
    );
    let leader_removed = session.party_view();
    assert_eq!(leader_removed.role, PartyRoleState::Closed);
    assert_eq!(leader_removed.leader_id, 0);
    assert!(leader_removed.members.is_empty());
    assert_eq!(
        session.request_party_action(PartyActionRequest::LeaveTeam),
        Err(PartyActionError::NotInParty)
    );
}

#[test]
fn rejected_or_unbound_team_sync_does_not_post_notices_or_clear_prompts() {
    let mut session = new_session();

    // Unbound player ignores sub 4 / sub 7 / sub 2
    feed_team_sync(
        &mut session,
        4,
        payload_member_event(2002, true, 0, 0, 0, "Inviter"),
    );
    feed_team_sync(&mut session, 7, payload_id_name(3003, "Applicant"));
    feed_team_sync(&mut session, 2, Vec::new());
    let unbound = session.party_view();
    assert_eq!(unbound.role, PartyRoleState::Unavailable);
    assert!(unbound.pending_invites.is_empty());
    assert!(unbound.pending_applies.is_empty());
    assert!(unbound.last_notice.is_none());

    bind_local_player(&mut session, 1001, "Hero");
    feed_team_sync(
        &mut session,
        4,
        payload_member_event(2002, true, 0, 0, 0, "Inviter"),
    );
    let prior_notice = session.party_view().last_notice.clone();

    // Blocked by NPC_FLAG_TEAM_CREATE_BLOCKED -> sub 2 must not post "Party created." or clear invite
    let local_key = session.sim.world.local_player.expect("local player");
    session
        .sim
        .world
        .get_mut(local_key)
        .expect("local entity")
        .entity_flags |= NPC_FLAG_TEAM_CREATE_BLOCKED;
    feed_team_sync(&mut session, 2, Vec::new());
    let blocked_view = session.party_view();
    assert_eq!(blocked_view.role, PartyRoleState::Closed);
    assert_eq!(blocked_view.pending_invites.len(), 1);
    assert_eq!(blocked_view.last_notice, prior_notice);
    session
        .sim
        .world
        .get_mut(local_key)
        .expect("local entity")
        .entity_flags &= !NPC_FLAG_TEAM_CREATE_BLOCKED;

    // Blocked by enmity -> sub 2 must not post "Party created." or clear invite
    let mut pk_payload = PacketWriter::new();
    pk_payload.write_u32_le(2);
    pk_payload.write_u32_le(9001);
    let pk_frame = encode_s2c(&ServerPacket::PlayerPkSync(S2cPlayerPkSync {
        sub_cmd: 3,
        payload: pk_payload.into_bytes_mut().to_vec(),
    }));
    assert!(session.feed_network_frame(&pk_frame));
    feed_team_sync(&mut session, 2, Vec::new());
    let enmity_view = session.party_view();
    assert_eq!(enmity_view.role, PartyRoleState::Closed);
    assert_eq!(enmity_view.pending_invites.len(), 1);
    assert_eq!(enmity_view.last_notice, prior_notice);

    // Inactive party ignores sub 10 / sub 12
    feed_team_sync(&mut session, 10, payload_id_name(2002, "Someone"));
    feed_team_sync(&mut session, 12, vec![2]);
    assert_eq!(session.party_view().last_notice, prior_notice);
}

#[test]
fn reject_invites_flag_from_login_and_toggle_suppresses_sub4_invites() {
    let mut session = new_session();
    // 0x0080 sets entity_flags bit 0x20 (reject_invites); 0x0200 sets bit 0x40 (team_flag_0x40).
    bind_local_player_with_flags(&mut session, 1001, "Hero", 0x0001 | 0x0080 | 0x0200);
    let initial = session.party_view();
    assert!(initial.reject_invites);
    assert!(initial.team_flag_0x40);

    feed_team_sync(
        &mut session,
        4,
        payload_member_event(2002, true, 0, 0, 0, "Inviter"),
    );
    let after_suppressed = session.party_view();
    assert!(after_suppressed.pending_invites.is_empty());
    assert!(after_suppressed.last_notice.is_none());

    // Disable via local toggle -> sub 4 is accepted; re-enable -> sub 4 is suppressed again.
    session
        .request_party_action(PartyActionRequest::SetRejectInvite { reject: false })
        .expect("clear reject");
    let _ = session.drain_outbound_packets();
    feed_team_sync(
        &mut session,
        4,
        payload_member_event(2002, true, 0, 0, 0, "Inviter"),
    );
    assert_eq!(session.party_view().pending_invites.len(), 1);

    session
        .request_party_action(PartyActionRequest::SetRejectInvite { reject: true })
        .expect("set reject");
    let _ = session.drain_outbound_packets();
    feed_team_sync(
        &mut session,
        4,
        payload_member_event(3003, true, 0, 0, 0, "InviterTwo"),
    );
    assert_eq!(session.party_view().pending_invites.len(), 1);
    assert_eq!(session.party_view().pending_invites[0].dw_id, 2002);
}

#[test]
fn party_view_projects_sub6_sub11_and_sub13() {
    let mut session = new_session();
    bind_local_player(&mut session, 1001, "Hero");

    feed_team_sync(
        &mut session,
        5,
        payload_full_snapshot(2002, 0, &[(2002, "LeaderTwo"), (1001, "Hero")]),
    );
    feed_team_sync(&mut session, 6, payload_joined_notice("LeaderTwo"));
    let joined_notice = session.party_view().last_notice.expect("joined notice");
    assert_eq!(joined_notice.kind, PartyNoticeKind::Joined);
    assert_eq!(joined_notice.text, "Joined LeaderTwo's party.");

    feed_team_sync(
        &mut session,
        11,
        payload_member_pos(&[(2002, 505, 1234, 5678)]),
    );
    feed_team_sync(
        &mut session,
        13,
        payload_member_attr(2002, true, 3, 4, 7, "LeaderTwo"),
    );

    let view = session.party_view();
    let leader = view
        .members
        .iter()
        .find(|m| m.dw_id == 2002)
        .expect("leader slot");
    assert_eq!(leader.map_id, 505);
    assert_eq!(leader.pos_x, 1234);
    assert_eq!(leader.pos_y, 5678);
    assert_eq!(leader.camp, 3);
    assert_eq!(leader.attr, 4);
    assert_eq!(leader.route, 7);
}

#[test]
fn party_member_attr_sync_overrides_online_and_name_in_views() {
    let mut session = new_session();
    bind_local_player(&mut session, 1001, "Hero");

    feed_team_sync(
        &mut session,
        5,
        payload_full_snapshot(2002, 0, &[(2002, "LeaderTwo"), (1001, "Hero")]),
    );
    assert_eq!(session.party_view().members.len(), 2);

    feed_team_sync(
        &mut session,
        13,
        payload_member_attr(2002, false, 4, 5, 8, "LeaderRenamed"),
    );

    let view = session.party_view();
    let hud = session.party_hud_members();
    for members in [&view.members, &hud] {
        let leader = members
            .iter()
            .find(|m| m.dw_id == 2002)
            .expect("member 2002 slot");
        assert!(!leader.online);
        assert_eq!(leader.camp, 4);
        assert_eq!(leader.attr, 5);
        assert_eq!(leader.route, 8);
        assert_eq!(leader.name, "LeaderRenamed");
    }
}

#[test]
fn party_pending_prompts_expire_after_ttl_on_advance_clock_ms() {
    let mut session = new_session();
    bind_local_player(&mut session, 1001, "Hero");
    session.advance_clock_ms(1_000);

    feed_team_sync(
        &mut session,
        4,
        payload_member_event(2002, true, 0, 0, 0, "InviterOne"),
    );
    session.advance_clock_ms(DEFAULT_PARTY_PROMPT_TTL_MS - 1);
    assert_eq!(session.party_view().pending_invites.len(), 1);
    session.advance_clock_ms(1);
    assert_eq!(session.party_view().pending_invites.len(), 0);

    feed_team_sync(&mut session, 2, Vec::new());
    feed_team_sync(&mut session, 7, payload_id_name(3003, "AppThree"));
    session.advance_clock_ms(DEFAULT_PARTY_PROMPT_TTL_MS - 1);
    assert_eq!(session.party_view().pending_applies.len(), 1);
    session.advance_clock_ms(1);
    assert_eq!(session.party_view().pending_applies.len(), 0);
}
