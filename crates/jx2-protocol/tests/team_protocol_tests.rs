use jx2_protocol::{
    C2sTeamCmd, ClientPacket, DecodePacket, EncodePacket, PacketReader, PacketWriter,
    ProtocolDispatcher, ProtocolError, S2cTeamMemberPos, S2cTeamSnapshotMember, S2cTeamSync,
    S2cTeamSyncEvent, ServerPacket, TeamSubCmd,
};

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

fn write_fixed_tcvn3(buf: &mut [u8], text: &str) {
    buf.fill(0);
    let encoded = jx2_data::utf8_to_tcvn3(text);
    let copy_len = encoded.len().min(buf.len().saturating_sub(1));
    buf[..copy_len].copy_from_slice(&encoded[..copy_len]);
}

#[test]
fn c2s_team_cmd_all_13_subcmds_roundtrip_and_param_offsets() {
    let cases: &[(C2sTeamCmd, u8, TeamSubCmd, i32, i32)] = &[
        (C2sTeamCmd::create_team(), 0, TeamSubCmd::CreateTeam, 0, 0),
        (C2sTeamCmd::close_team(), 1, TeamSubCmd::CloseTeam, 0, 0),
        (C2sTeamCmd::dismiss_team(), 2, TeamSubCmd::DismissTeam, 0, 0),
        (
            C2sTeamCmd::invite_player(1001),
            3,
            TeamSubCmd::InviteJoin,
            1001,
            0,
        ),
        (
            C2sTeamCmd::apply_to_team(2002),
            4,
            TeamSubCmd::ApplyJoin,
            2002,
            0,
        ),
        (C2sTeamCmd::leave_team(), 5, TeamSubCmd::LeaveTeam, 0, 0),
        (
            C2sTeamCmd::reply_invite(3003, true),
            6,
            TeamSubCmd::ReplyInvite,
            3003,
            1,
        ),
        (
            C2sTeamCmd::reply_invite(3003, false),
            6,
            TeamSubCmd::ReplyInvite,
            3003,
            0,
        ),
        (
            C2sTeamCmd::reply_apply(4004, true),
            7,
            TeamSubCmd::ReplyApply,
            4004,
            1,
        ),
        (
            C2sTeamCmd::reply_apply(4004, false),
            7,
            TeamSubCmd::ReplyApply,
            4004,
            0,
        ),
        (
            C2sTeamCmd::kick_member(5005),
            8,
            TeamSubCmd::KickMember,
            5005,
            0,
        ),
        (
            C2sTeamCmd::transfer_leader(6006),
            9,
            TeamSubCmd::TransferLeader,
            6006,
            0,
        ),
        (
            C2sTeamCmd::set_loot_mode(2),
            10,
            TeamSubCmd::SetLootMode,
            0,
            2,
        ),
        (
            C2sTeamCmd::set_loot_mode(99),
            10,
            TeamSubCmd::SetLootMode,
            0,
            3,
        ),
        (
            C2sTeamCmd::set_reject_invite(true),
            11,
            TeamSubCmd::SetRejectInvite,
            0,
            1,
        ),
        (
            C2sTeamCmd::set_reject_invite(false),
            11,
            TeamSubCmd::SetRejectInvite,
            0,
            0,
        ),
        (
            C2sTeamCmd::set_team_flag_0x40(true),
            12,
            TeamSubCmd::SetTeamFlag0x40,
            0,
            1,
        ),
        (
            C2sTeamCmd::set_team_flag_0x40(false),
            12,
            TeamSubCmd::SetTeamFlag0x40,
            0,
            0,
        ),
    ];

    let mut dispatcher = ProtocolDispatcher::new();
    for &(cmd, raw_sub, expected_sub, expected_p1, expected_p2) in cases {
        assert_eq!(cmd.sub_cmd, expected_sub);
        assert_eq!(cmd.sub_cmd as u8, raw_sub);
        assert_eq!(cmd.param1, expected_p1);
        assert_eq!(cmd.param2, expected_p2);

        let mut writer = PacketWriter::new();
        cmd.encode(&mut writer).expect("encode C2sTeamCmd");
        let bytes = writer.freeze();
        assert_eq!(bytes.len(), 10);
        assert_eq!(bytes[0], 0x2a);
        assert_eq!(bytes[1], raw_sub);
        assert_eq!(&bytes[2..6], &expected_p1.to_le_bytes());
        assert_eq!(&bytes[6..10], &expected_p2.to_le_bytes());

        let decoded =
            C2sTeamCmd::decode(&mut PacketReader::new(&bytes)).expect("decode C2sTeamCmd");
        assert_eq!(decoded, cmd);

        let wire = dispatcher
            .encode_c2s(&ClientPacket::Team(cmd))
            .expect("dispatcher encode");
        assert_eq!(wire.as_ref(), bytes.as_ref());
        let rt = dispatcher.decode_c2s(&wire).expect("dispatcher decode");
        assert_eq!(rt, ClientPacket::Team(cmd));
    }
}

#[test]
fn s2c_team_sync_all_14_subtypes_decode_exact_wire_bytes() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 0: AddMember (46 B)
    let mut p0 = vec![0u8; 40];
    p0[0..4].copy_from_slice(&1002u32.to_le_bytes());
    p0[4] = 1;
    p0[5] = 2;
    p0[6] = 75;
    p0[7] = 14;
    write_fixed_tcvn3(&mut p0[8..40], "Tiểu Long");
    let pkt0 = match dispatcher
        .decode_s2c(&build_s2c_0x39_frame(0, &p0))
        .expect("sub 0")
    {
        ServerPacket::TeamSync(p) => p,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(
        pkt0.decode_event().expect("sub 0 event"),
        S2cTeamSyncEvent::AddMember {
            member_dw_id: 1002,
            online: true,
            camp: 2,
            attr: 75,
            route: 14,
            name: "Tiểu Long".to_owned(),
        }
    );

    // 1: RemoveMember (46 B)
    let mut p1 = vec![0u8; 40];
    p1[0..4].copy_from_slice(&1002u32.to_le_bytes());
    write_fixed_tcvn3(&mut p1[8..40], "Tiểu Long");
    let pkt1 = S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(1, &p1))).unwrap();
    assert_eq!(
        pkt1.decode_event().unwrap(),
        S2cTeamSyncEvent::RemoveMember {
            member_dw_id: 1002,
            name: "Tiểu Long".to_owned(),
        }
    );

    // 2: CreateTeam (6 B) & 3: DisbandTeam (6 B)
    let pkt2 = S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(2, &[]))).unwrap();
    assert_eq!(pkt2.decode_event().unwrap(), S2cTeamSyncEvent::CreateTeam);
    let pkt3 = S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(3, &[]))).unwrap();
    assert_eq!(pkt3.decode_event().unwrap(), S2cTeamSyncEvent::DisbandTeam);

    // 4: InviteReceived (46 B)
    let mut p4 = vec![0u8; 40];
    p4[0..4].copy_from_slice(&3001u32.to_le_bytes());
    write_fixed_tcvn3(&mut p4[8..40], "Đội Trưởng");
    let pkt4 = S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(4, &p4))).unwrap();
    assert_eq!(
        pkt4.decode_event().unwrap(),
        S2cTeamSyncEvent::InviteReceived {
            inviter_dw_id: 3001,
            inviter_name: "Đội Trưởng".to_owned(),
        }
    );

    // 5: FullSnapshot (`73 + 21*2 = 115` B payload, `121` B total)
    let mut p5 = vec![0u8; 73 + 21 * 2];
    p5[0..4].copy_from_slice(&1001u32.to_le_bytes());
    p5[4..8].copy_from_slice(&2u32.to_le_bytes());
    p5[8] = 3; // loot_mode
    p5[9..13].copy_from_slice(&1001u32.to_le_bytes());
    p5[13..17].copy_from_slice(&1002u32.to_le_bytes());
    p5[41] = 1;
    p5[42] = 0;
    p5[49] = 1;
    p5[50] = 2;
    p5[57] = 80;
    p5[58] = 75;
    p5[65] = 6;
    p5[66] = 14;
    write_fixed_tcvn3(&mut p5[73..94], "Anh Hùng");
    write_fixed_tcvn3(&mut p5[94..115], "Tiểu Long");
    let pkt5 = S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(5, &p5))).unwrap();
    assert_eq!(
        pkt5.decode_event().unwrap(),
        S2cTeamSyncEvent::FullSnapshot {
            leader_id: 1001,
            loot_mode: 3,
            members: vec![
                S2cTeamSnapshotMember {
                    dw_id: 1001,
                    online: true,
                    camp: 1,
                    attr: 80,
                    route: 6,
                    name: "Anh Hùng".to_owned(),
                },
                S2cTeamSnapshotMember {
                    dw_id: 1002,
                    online: false,
                    camp: 2,
                    attr: 75,
                    route: 14,
                    name: "Tiểu Long".to_owned(),
                },
            ],
        }
    );

    // 6: JoinedNotice
    let mut p6 = jx2_data::utf8_to_tcvn3("Đội Trưởng");
    p6.push(0);
    let pkt6 = S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(6, &p6))).unwrap();
    assert_eq!(
        pkt6.decode_event().unwrap(),
        S2cTeamSyncEvent::JoinedNotice {
            leader_name: "Đội Trưởng".to_owned(),
        }
    );

    // 7, 8, 9, 10: dw_id + 4B + NUL-term name
    for (sub, expected_fn) in [
        (
            7u8,
            (|id, name| S2cTeamSyncEvent::ApplyReceived {
                applicant_dw_id: id,
                applicant_name: name,
            }) as fn(u32, String) -> S2cTeamSyncEvent,
        ),
        (8u8, |id, name| S2cTeamSyncEvent::RejectedNoticeA {
            target_dw_id: id,
            target_name: name,
        }),
        (9u8, |id, name| S2cTeamSyncEvent::RejectedNoticeB {
            target_dw_id: id,
            target_name: name,
        }),
        (10u8, |id, name| S2cTeamSyncEvent::LeaderChanged {
            new_leader_dw_id: id,
            new_leader_name: name,
        }),
    ] {
        let mut p = Vec::new();
        p.extend_from_slice(&4444u32.to_le_bytes());
        p.extend_from_slice(&[0u8; 4]);
        p.extend_from_slice(&jx2_data::utf8_to_tcvn3("Hiệp Khách"));
        p.push(0);
        let pkt =
            S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(sub, &p))).unwrap();
        assert_eq!(
            pkt.decode_event().unwrap(),
            expected_fn(4444, "Hiệp Khách".to_owned())
        );
    }

    // 11: MemberPosSync (`4 + 11*2 = 26` B payload)
    let mut p11 = Vec::new();
    p11.extend_from_slice(&2u32.to_le_bytes());
    p11.extend_from_slice(&1001u32.to_le_bytes());
    p11.push(0xAA); // blood_step=10, mana_step=10
    p11.extend_from_slice(&100u16.to_le_bytes());
    p11.extend_from_slice(&1600u16.to_le_bytes());
    p11.extend_from_slice(&3200u16.to_le_bytes());
    p11.extend_from_slice(&1002u32.to_le_bytes());
    p11.push(0x55); // blood_step=5, mana_step=5
    p11.extend_from_slice(&200u16.to_le_bytes());
    p11.extend_from_slice(&1920u16.to_le_bytes());
    p11.extend_from_slice(&3520u16.to_le_bytes());
    let pkt11 =
        S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(11, &p11))).unwrap();
    assert_eq!(
        pkt11.decode_event().unwrap(),
        S2cTeamSyncEvent::MemberPosSync {
            entries: vec![
                S2cTeamMemberPos {
                    dw_id: 1001,
                    blood_step: 10,
                    mana_step: 10,
                    map_id: 100,
                    pos_x: 1600,
                    pos_y: 3200,
                },
                S2cTeamMemberPos {
                    dw_id: 1002,
                    blood_step: 5,
                    mana_step: 5,
                    map_id: 200,
                    pos_x: 1920,
                    pos_y: 3520,
                },
            ],
        }
    );

    // 12: LootModeSync (1 B payload)
    let pkt12 =
        S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(12, &[2]))).unwrap();
    assert_eq!(
        pkt12.decode_event().unwrap(),
        S2cTeamSyncEvent::LootModeSync { loot_mode: 2 }
    );

    // 13: MemberAttrSync
    let mut p13 = [1002u32.to_le_bytes().as_slice(), &[1, 3, 88, 17]].concat();
    p13.extend_from_slice(&jx2_data::utf8_to_tcvn3("Tiểu Long"));
    p13.push(0);
    let pkt13 =
        S2cTeamSync::decode(&mut PacketReader::new(&build_s2c_0x39_frame(13, &p13))).unwrap();
    assert_eq!(
        pkt13.decode_event().unwrap(),
        S2cTeamSyncEvent::MemberAttrSync {
            member_dw_id: 1002,
            online: true,
            camp: 3,
            attr: 88,
            route: 17,
            name: "Tiểu Long".to_owned(),
        }
    );
}

#[test]
fn s2c_team_sync_rejects_malformed_lengths_and_invalid_subcmds() {
    assert!(matches!(
        S2cTeamSync::new(0, vec![0; 39]).decode_event(),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x39,
            expected: 40,
            actual: 39
        })
    ));
    assert!(matches!(
        S2cTeamSync::new(1, vec![0; 41]).decode_event(),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x39,
            expected: 40,
            actual: 41
        })
    ));
    assert!(matches!(
        S2cTeamSync::new(2, vec![1]).decode_event(),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x39,
            expected: 0,
            actual: 1
        })
    ));
    assert!(matches!(
        S2cTeamSync::new(3, vec![1]).decode_event(),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x39,
            expected: 0,
            actual: 1
        })
    ));
    assert!(matches!(
        S2cTeamSync::new(4, vec![0; 12]).decode_event(),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x39,
            expected: 40,
            actual: 12
        })
    ));

    // Sub 5: count 0 and count 9 invalid, plus truncated tail rejected
    let mut p5_bad_count = vec![0u8; 73];
    p5_bad_count[4..8].copy_from_slice(&0u32.to_le_bytes());
    assert!(matches!(
        S2cTeamSync::new(5, p5_bad_count).decode_event(),
        Err(ProtocolError::InvalidField(_))
    ));
    let mut p5_over_count = vec![0u8; 73];
    p5_over_count[4..8].copy_from_slice(&9u32.to_le_bytes());
    assert!(matches!(
        S2cTeamSync::new(5, p5_over_count).decode_event(),
        Err(ProtocolError::InvalidField(_))
    ));
    let mut p5_short_tail = vec![0u8; 73 + 20];
    p5_short_tail[4..8].copy_from_slice(&1u32.to_le_bytes());
    assert!(matches!(
        S2cTeamSync::new(5, p5_short_tail).decode_event(),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x39,
            expected: 94,
            actual: 93
        })
    ));

    assert!(matches!(
        S2cTeamSync::new(6, vec![]).decode_event(),
        Err(ProtocolError::LengthMismatch { .. })
    ));
    for sub in [7u8, 8, 9, 10, 13] {
        assert!(matches!(
            S2cTeamSync::new(sub, vec![0; 7]).decode_event(),
            Err(ProtocolError::LengthMismatch {
                opcode: 0x39,
                expected: 8,
                actual: 7
            })
        ));
    }

    let mut p11_bad = vec![0u8; 10];
    p11_bad[0..4].copy_from_slice(&1u32.to_le_bytes());
    assert!(matches!(
        S2cTeamSync::new(11, p11_bad).decode_event(),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x39,
            expected: 15,
            actual: 10
        })
    ));
    assert!(matches!(
        S2cTeamSync::new(12, vec![1, 2]).decode_event(),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x39,
            expected: 1,
            actual: 2
        })
    ));
    assert_eq!(
        S2cTeamSync::new(14, vec![]).decode_event(),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x39,
            sub_opcode: 14
        })
    );
}
