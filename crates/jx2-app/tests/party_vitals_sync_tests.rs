use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    DecodePacket, PacketReader, PacketWriter, ProtocolDispatcher, S2cTeamMemberPos, S2cTeamSync,
    S2cTeamSyncEvent, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, WorldSimulation, MAX_TEAM_VITAL_STEP, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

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

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn build_s2c_0x39_frame(sub_cmd: u8, payload: &[u8]) -> Vec<u8> {
    let total_len = 6 + payload.len();
    let w_len = (total_len - 1) as u32;
    let mut frame = Vec::with_capacity(total_len);
    frame.push(0x39);
    frame.extend_from_slice(&w_len.to_le_bytes());
    frame.push(sub_cmd);
    frame.extend_from_slice(payload);
    frame
}

fn write_fixed_cstr(writer: &mut PacketWriter, s: &str, len: usize) {
    let mut buf = vec![0u8; len];
    let bytes = s.as_bytes();
    let copy_len = bytes.len().min(len.saturating_sub(1));
    buf[..copy_len].copy_from_slice(&bytes[..copy_len]);
    writer.write_bytes(&buf);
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

fn payload_member_pos_vitals(entries: &[(u32, u8, u16, u16, u16)]) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(entries.len() as u32);
    for &(dw_id, packed_vitals, map_id, pos_x, pos_y) in entries {
        w.write_u32_le(dw_id);
        w.write_u8(packed_vitals);
        w.write_u16_le(map_id);
        w.write_u16_le(pos_x);
        w.write_u16_le(pos_y);
    }
    w.into_bytes_mut().to_vec()
}

fn bind_local_player(session: &mut GameSession, player_id: u32, name: &str, level: u8) {
    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    }));
    assert!(session.feed_network_frame(&sync_world));

    let player_sync = encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
        S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level,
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
            mana: 100,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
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
    assert!(session.feed_network_frame(&player_sync));
    let _ = session.drain_outbound_packets();
}

fn spawn_aoi_player(session: &mut GameSession, dw_id: u32, name: &str, level: u16) {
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
    entity.level = level;
    session
        .sim
        .world
        .spawn_entity(entity)
        .expect("spawn AOI player");
}

#[test]
fn s2c_0x39_sub11_decodes_packed_blood_and_mana_nibbles() {
    let payload = payload_member_pos_vitals(&[
        (1001, 0x94, 150, 1200, 2400),
        (1002, 0x00, 200, 1600, 3200),
        (1003, 0xff, 350, 1920, 3840),
    ]);
    let frame = build_s2c_0x39_frame(11, &payload);
    let pkt = S2cTeamSync::decode(&mut PacketReader::new(&frame)).expect("decode S2C 0x39 sub 11");
    assert_eq!(
        pkt.decode_event().expect("decode sub 11 event"),
        S2cTeamSyncEvent::MemberPosSync {
            entries: vec![
                S2cTeamMemberPos {
                    dw_id: 1001,
                    blood_step: 9,
                    mana_step: 4,
                    map_id: 150,
                    pos_x: 1200,
                    pos_y: 2400,
                },
                S2cTeamMemberPos {
                    dw_id: 1002,
                    blood_step: 0,
                    mana_step: 0,
                    map_id: 200,
                    pos_x: 1600,
                    pos_y: 3200,
                },
                S2cTeamMemberPos {
                    dw_id: 1003,
                    blood_step: 15,
                    mana_step: 15,
                    map_id: 350,
                    pos_x: 1920,
                    pos_y: 3840,
                },
            ],
        }
    );
}

#[test]
fn party_hud_members_and_party_view_sync_vitals_position_and_aoi_level() {
    let sim = WorldSimulation::new(real_vfs()).expect("world simulation init");
    let mut session = GameSession::new(sim);

    const LOCAL_ID: u32 = 1001;
    const ALLY_AOI_ID: u32 = 2002;
    const ALLY_FAR_ID: u32 = 2003;
    const ALLY_ZERO_LV_ID: u32 = 2004;

    bind_local_player(&mut session, LOCAL_ID, "LeaderA", 42);
    spawn_aoi_player(&mut session, ALLY_AOI_ID, "AllyB", 77);
    spawn_aoi_player(&mut session, ALLY_ZERO_LV_ID, "AllyZero", 0);

    // 1. Feed FullSnapshot (`sub 5`): initial blood_step/mana_step seed to 15 (`MAX_TEAM_VITAL_STEP`).
    let snap_frame = build_s2c_0x39_frame(
        5,
        &payload_full_snapshot(
            LOCAL_ID,
            1,
            &[
                (LOCAL_ID, "LeaderA"),
                (ALLY_AOI_ID, "AllyB"),
                (ALLY_FAR_ID, "AllyFar"),
                (ALLY_ZERO_LV_ID, "AllyZero"),
            ],
        ),
    );
    assert!(session.feed_network_frame(&snap_frame));

    let initial_hud = session.party_hud_members();
    assert_eq!(initial_hud.len(), 4);
    for member in &initial_hud {
        assert_eq!(member.blood_step, MAX_TEAM_VITAL_STEP);
        assert_eq!(member.mana_step, MAX_TEAM_VITAL_STEP);
    }
    assert_eq!(initial_hud[0].level, Some(42));
    assert_eq!(initial_hud[1].level, Some(77));
    assert_eq!(initial_hud[2].level, None);
    assert_eq!(initial_hud[3].level, None);
    assert_eq!(session.party_view().members, initial_hud);

    // 2. Feed raw `S2C 0x39 sub 11` bytes through `feed_network_frame`.
    let sub11_frame = build_s2c_0x39_frame(
        11,
        &payload_member_pos_vitals(&[
            (ALLY_AOI_ID, 0x94, 305, 1612, 3224),
            (ALLY_FAR_ID, 0x00, 410, 2048, 4096),
            (LOCAL_ID, 0xff, 305, 1600, 3200),
        ]),
    );
    assert!(session.feed_network_frame(&sub11_frame));

    let updated_hud = session.party_hud_members();
    assert_eq!(updated_hud[0].dw_id, LOCAL_ID);
    assert_eq!(updated_hud[0].blood_step, 15);
    assert_eq!(updated_hud[0].mana_step, 15);
    assert_eq!(updated_hud[0].map_id, 305);
    assert_eq!(updated_hud[0].pos_x, 1600);
    assert_eq!(updated_hud[0].pos_y, 3200);
    assert_eq!(updated_hud[0].level, Some(42));

    assert_eq!(updated_hud[1].dw_id, ALLY_AOI_ID);
    assert_eq!(updated_hud[1].blood_step, 9);
    assert_eq!(updated_hud[1].mana_step, 4);
    assert_eq!(updated_hud[1].map_id, 305);
    assert_eq!(updated_hud[1].pos_x, 1612);
    assert_eq!(updated_hud[1].pos_y, 3224);
    assert_eq!(updated_hud[1].level, Some(77));

    assert_eq!(updated_hud[2].dw_id, ALLY_FAR_ID);
    assert_eq!(updated_hud[2].blood_step, 0);
    assert_eq!(updated_hud[2].mana_step, 0);
    assert_eq!(updated_hud[2].map_id, 410);
    assert_eq!(updated_hud[2].pos_x, 2048);
    assert_eq!(updated_hud[2].pos_y, 4096);
    assert_eq!(updated_hud[2].level, None);

    // Unmentioned member retains initial full vitals.
    assert_eq!(updated_hud[3].dw_id, ALLY_ZERO_LV_ID);
    assert_eq!(updated_hud[3].blood_step, MAX_TEAM_VITAL_STEP);
    assert_eq!(updated_hud[3].mana_step, MAX_TEAM_VITAL_STEP);
    assert_eq!(updated_hud[3].level, None);

    assert_eq!(session.party_view().members, updated_hud);
}
