use jx2_protocol::{
    C2sMasterPrentice, C2sNotify, C2sNotifyBig, C2sNotifyEnvelope, C2sOnNotifyString, C2sOpcode,
    C2sPlayerSelectResult, C2sTeamCmd, ClientPacket, DecodePacket, EncodePacket, GamePacket,
    MasterPrenticeChild, MasterPrenticeMapEntry, MasterPrenticeNode, MasterPrenticePendingEntry,
    PacketReader, PacketWriter, ProtocolDispatcher, ProtocolError, S2cFriendRelationGroup,
    S2cFriendRelationMember, S2cFriendRelationSync, S2cInteractiveCleanSync,
    S2cInteractiveFlagSync, S2cInteractiveRequest, S2cInteractiveResponse, S2cMasterPrenticeSync,
    S2cPlayerShowChat, S2cTeamSync, ServerPacket, TeamSubCmd,
};

#[test]
fn test_player_show_chat_roundtrip() {
    let chat = S2cPlayerShowChat::new(
        9,          // System Info (SO2GameSvrD VA 0x00652292)
        0xffff00ff, // Magenta
        "Hệ thống: Chào mừng đại hiệp bước vào giang hồ!",
    );
    assert_eq!(chat.opcode(), 0x28);

    let mut writer = PacketWriter::new();
    chat.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    let msg_bytes = jx2_data::utf8_to_tcvn3(&chat.msg);
    let expected_len = S2cPlayerShowChat::HEADER_SIZE + msg_bytes.len() + 1; // +1 for NUL terminator
    assert_eq!(bytes.len(), expected_len);
    assert_eq!(bytes[0], 0x28);

    let w_len = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]) as usize;
    assert_eq!(w_len + 1, expected_len);
    assert_eq!(bytes[5], 9); // msg_type
    assert_eq!(&bytes[6..10], &0xffff00ffu32.to_le_bytes()); // Color

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerShowChat::decode(&mut reader).unwrap();
    assert_eq!(decoded.msg_type, chat.msg_type);
    assert_eq!(decoded.color, chat.color);
    assert_eq!(decoded.msg, chat.msg);
    assert!(reader.is_empty());

    // Non-zero upper length bytes at +0x03..+0x05 must trigger PacketTooLarge, not silent truncation
    let mut bad_upper = bytes.to_vec();
    bad_upper[3] = 1;
    assert!(matches!(
        S2cPlayerShowChat::decode(&mut PacketReader::new(&bad_upper)),
        Err(ProtocolError::PacketTooLarge { .. })
    ));

    // Test empty message (always has trailing NUL -> 15 bytes)
    let empty_chat = S2cPlayerShowChat::new(0, 0xffffffff, "");
    let mut writer = PacketWriter::new();
    empty_chat.encode(&mut writer).unwrap();
    let empty_bytes = writer.freeze();
    assert_eq!(empty_bytes.len(), 15);
    let mut reader = PacketReader::new(&empty_bytes);
    let decoded_empty = S2cPlayerShowChat::decode(&mut reader).unwrap();
    assert_eq!(decoded_empty.msg, "");
}

#[test]
fn test_team_command_all_subcmds() {
    for raw_sub in 0..=12u8 {
        let sub = TeamSubCmd::try_from(raw_sub).expect("Valid subcmd 0..=12");
        let cmd = C2sTeamCmd::new(sub, 5001 + raw_sub as i32, 1);
        assert_eq!(cmd.opcode(), 0x2a);
        assert_eq!(C2sTeamCmd::PACKET_SIZE, 10);

        let mut writer = PacketWriter::new();
        cmd.encode(&mut writer).unwrap();
        let bytes = writer.freeze();

        assert_eq!(bytes.len(), 10);
        assert_eq!(bytes[0], 0x2a);
        assert_eq!(bytes[1], raw_sub);
        assert_eq!(&bytes[2..6], &(5001 + raw_sub as i32).to_le_bytes());
        assert_eq!(&bytes[6..10], &1i32.to_le_bytes());

        let mut reader = PacketReader::new(&bytes);
        let decoded = C2sTeamCmd::decode(&mut reader).unwrap();
        assert_eq!(decoded, cmd);
        assert!(reader.is_empty());
    }

    // Test invalid subcmd (> 12)
    let invalid_bytes = vec![0x2au8, 13, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut reader = PacketReader::new(&invalid_bytes);
    assert_eq!(
        C2sTeamCmd::decode(&mut reader),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x2a,
            sub_opcode: 13,
        })
    );
}

#[test]
fn test_team_helpers() {
    let create = C2sTeamCmd::create_team();
    assert_eq!(create.sub_cmd, TeamSubCmd::CreateTeam);

    let invite = C2sTeamCmd::invite_player(12345);
    assert_eq!(invite.sub_cmd, TeamSubCmd::InviteJoin);
    assert_eq!(invite.param1, 12345);

    let apply = C2sTeamCmd::apply_to_team(67890);
    assert_eq!(apply.sub_cmd, TeamSubCmd::ApplyJoin);
    assert_eq!(apply.param1, 67890);

    let reply = C2sTeamCmd::reply_invite(12345, true);
    assert_eq!(reply.sub_cmd, TeamSubCmd::ReplyInvite);
    assert_eq!(reply.param2, 1);

    let leave = C2sTeamCmd::leave_team();
    assert_eq!(leave.sub_cmd, TeamSubCmd::LeaveTeam);
}

#[test]
fn test_team_sync_roundtrip() {
    let payload = vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08];
    let sync = S2cTeamSync::new(3, payload.clone());
    assert_eq!(sync.opcode(), 0x39);

    let mut writer = PacketWriter::new();
    sync.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 6 + payload.len());
    assert_eq!(bytes[0], 0x39);
    let w_len = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]) as usize;
    assert_eq!(w_len + 1, bytes.len());
    assert_eq!(bytes[5], 3); // sub_cmd at +0x05
    assert_eq!(&bytes[6..], &payload[..]);

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cTeamSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, sync);
    assert!(reader.is_empty());

    // Non-zero upper bytes in u32 wLength (+0x03..+0x05) must fail PacketTooLarge
    let mut bad_upper = bytes.to_vec();
    bad_upper[3] = 1;
    assert!(matches!(
        S2cTeamSync::decode(&mut PacketReader::new(&bad_upper)),
        Err(ProtocolError::PacketTooLarge { .. })
    ));
}

#[test]
fn test_player_select_result_variable_size() {
    let select = C2sPlayerSelectResult::new(2, 100, 200, 300, vec![1, 2, 3, 4]);
    assert_eq!(select.opcode(), 0x65);
    assert_eq!(C2sPlayerSelectResult::BASE_PACKET_SIZE, 18);

    let mut writer = PacketWriter::new();
    select.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 18 + 4);
    assert_eq!(bytes[0], 0x65);
    let w_len = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]) as usize;
    assert_eq!(w_len + 1, 18 + 4);

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPlayerSelectResult::decode(&mut reader).unwrap();
    assert_eq!(decoded, select);
    assert!(reader.is_empty());
}

#[test]
fn test_notify_envelope_small_and_big() {
    // 1. Standard Notify (0x26, 6 bytes)
    let notify = C2sNotifyEnvelope::standard(5, 0x12345678);
    assert_eq!(notify.opcode(), C2sOpcode::Notify as u8);

    let mut writer = PacketWriter::new();
    notify.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 6);
    assert_eq!(bytes[0], 0x26);
    assert_eq!(bytes[1], 5);
    assert_eq!(&bytes[2..6], &0x12345678u32.to_le_bytes());

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sNotifyEnvelope::decode(&mut reader).unwrap();
    assert_eq!(decoded, notify);
    assert!(reader.is_empty());

    // 2. NotifyBig (0x55, 10 bytes)
    let notify_big = C2sNotifyEnvelope::big(18, 0x11112222, 0x33334444);
    assert_eq!(notify_big.opcode(), C2sOpcode::NotifyBig as u8);

    let mut writer = PacketWriter::new();
    notify_big.encode(&mut writer).unwrap();
    let bytes_big = writer.freeze();

    assert_eq!(bytes_big.len(), 10);
    assert_eq!(bytes_big[0], 0x55);
    assert_eq!(bytes_big[1], 18);
    assert_eq!(&bytes_big[2..6], &0x11112222u32.to_le_bytes());
    assert_eq!(&bytes_big[6..10], &0x33334444u32.to_le_bytes());

    let mut reader = PacketReader::new(&bytes_big);
    let decoded_big = C2sNotifyEnvelope::decode(&mut reader).unwrap();
    assert_eq!(decoded_big, notify_big);
    assert!(reader.is_empty());
}

#[test]
fn test_c2s_notify_pet_and_master_prentice_constants() {
    let cases = [
        (C2sNotify::pet_dismiss(2), 0x3fu8, 2u32),
        (C2sNotify::pet_summon_or_rest(-1), 0x40u8, u32::MAX),
        (C2sNotify::pet_summon_or_rest(1), 0x40u8, 1u32),
        (C2sNotify::pet_auxiliary(7), 0x41u8, 7u32),
        (C2sNotify::pet_call(3), 0x42u8, 3u32),
        (C2sNotify::pet_lock(4), 0x67u8, 4u32),
        (C2sNotify::master_prentice_create_task(), 0x33u8, 1u32),
    ];

    let mut dispatcher = ProtocolDispatcher::new();
    for (pkt, expected_sub, expected_param) in cases {
        assert_eq!(pkt.sub_opcode, expected_sub);
        assert_eq!(pkt.param, expected_param);
        let wire = dispatcher
            .encode_c2s(&ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)))
            .unwrap();
        assert_eq!(wire.len(), 6);
        assert_eq!(wire[0], 0x26);
        assert_eq!(wire[1], expected_sub);
        assert_eq!(&wire[2..6], &expected_param.to_le_bytes());
        assert_eq!(
            dispatcher.decode_c2s(&wire).unwrap(),
            ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt))
        );
    }
}

#[test]
fn test_c2s_on_notify_string_pet_rename_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();
    let pkt = C2sOnNotifyString::pet_rename(2, "Tiểu Hổ");
    assert_eq!(pkt.opcode(), 0x63);
    assert_eq!(pkt.sub_opcode, C2sOnNotifyString::SUB_PET_RENAME);

    let wire = dispatcher
        .encode_c2s(&ClientPacket::OnNotifyString(pkt.clone()))
        .unwrap();
    assert_eq!(wire.len(), 38);
    assert_eq!(wire[0], 0x63);
    assert_eq!(wire[1], 0x00);
    assert_eq!(&wire[2..6], &2u32.to_le_bytes());
    assert_eq!(wire[37], 0x00);

    let decoded = dispatcher.decode_c2s(&wire).unwrap();
    assert_eq!(decoded, ClientPacket::OnNotifyString(pkt));

    let short = vec![0x63u8; 37];
    assert_eq!(
        C2sOnNotifyString::decode(&mut PacketReader::new(&short)),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x63,
            expected: 38,
            actual: 37,
        })
    );
}

#[test]
fn test_c2s_master_prentice_all_subcmds_and_exact_sizes() {
    let cases = [
        (C2sMasterPrentice::Command { sub_cmd: 0x03 }, 6usize),
        (C2sMasterPrentice::Command { sub_cmd: 0x05 }, 6),
        (C2sMasterPrentice::query_tree(), 6),
        (
            C2sMasterPrentice::WithU32 {
                sub_cmd: 0x00,
                param: 0x1122_3344,
            },
            10,
        ),
        (
            C2sMasterPrentice::WithU32 {
                sub_cmd: 0x04,
                param: 0x5566_7788,
            },
            10,
        ),
        (
            C2sMasterPrentice::WithU32 {
                sub_cmd: 0x0b,
                param: 99,
            },
            10,
        ),
        (C2sMasterPrentice::WithU32AndU8 { param: 42, flag: 1 }, 11),
        (
            C2sMasterPrentice::WithName {
                sub_cmd: 0x02,
                name: "Sư Phụ".to_string(),
            },
            38,
        ),
        (
            C2sMasterPrentice::WithName {
                sub_cmd: 0x07,
                name: "Đệ Tử".to_string(),
            },
            38,
        ),
        (
            C2sMasterPrentice::WithName {
                sub_cmd: 0x08,
                name: "Bằng Hữu".to_string(),
            },
            38,
        ),
        (
            C2sMasterPrentice::WithName {
                sub_cmd: 0x09,
                name: "Kiếm Khách".to_string(),
            },
            38,
        ),
        (
            C2sMasterPrentice::WithNameAndU32 {
                sub_cmd: 0x0a,
                name: "Tiểu Long".to_string(),
                param: 7,
            },
            42,
        ),
        (
            C2sMasterPrentice::WithNameAndU32 {
                sub_cmd: 0x0c,
                name: "Tiểu Long".to_string(),
                param: 8,
            },
            42,
        ),
        (
            C2sMasterPrentice::WithNameAndU32 {
                sub_cmd: 0x0d,
                name: "Tiểu Long".to_string(),
                param: 9,
            },
            42,
        ),
        (
            C2sMasterPrentice::change_words("Hành hiệp trượng nghĩa!"),
            134,
        ),
    ];

    let mut dispatcher = ProtocolDispatcher::new();
    for (pkt, expected_len) in cases {
        assert_eq!(pkt.opcode(), 0x57);
        let wire = dispatcher
            .encode_c2s(&ClientPacket::MasterPrentice(pkt.clone()))
            .unwrap();
        assert_eq!(wire.len(), expected_len);
        assert_eq!(wire[0], 0x57);
        let w_len = u32::from_le_bytes([wire[1], wire[2], wire[3], wire[4]]) as usize;
        assert_eq!(w_len + 1, expected_len);
        assert_eq!(wire[5], pkt.sub_cmd());

        let decoded = dispatcher.decode_c2s(&wire).unwrap();
        assert_eq!(decoded, ClientPacket::MasterPrentice(pkt));
    }

    let bad_sub = [0x57u8, 5, 0, 0, 0, 0x0f];
    assert_eq!(
        C2sMasterPrentice::decode(&mut PacketReader::new(&bad_sub)),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x57,
            sub_opcode: 0x0f,
        })
    );
}

#[test]
fn test_s2c_friend_relation_sync_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();
    let packets = [
        S2cFriendRelationSync::Snapshot {
            header_byte: 0,
            groups: vec![
                S2cFriendRelationGroup {
                    group: "Hảo hữu".to_string(),
                    members: vec![S2cFriendRelationMember {
                        online: true,
                        name: "Lệnh Hồ Xung".to_string(),
                        friendliness: 120,
                    }],
                },
                S2cFriendRelationGroup {
                    group: "Phối ngẫu".to_string(),
                    members: vec![S2cFriendRelationMember {
                        online: true,
                        name: "Nhậm Doanh Doanh".to_string(),
                        friendliness: 9999,
                    }],
                },
            ],
        },
        S2cFriendRelationSync::SingleRelation {
            rel_type: S2cFriendRelationSync::REL_SPOUSE,
            state: 1,
            reserved_0b: 0,
            name: "Nhậm Doanh Doanh".to_string(),
        },
        S2cFriendRelationSync::Offline {
            header_byte: 0,
            reserved: 0,
            name: "Lệnh Hồ Xung".to_string(),
        },
        S2cFriendRelationSync::Online {
            state: 1,
            reserved: 0x0001_0002,
            name: "Lệnh Hồ Xung".to_string(),
        },
        S2cFriendRelationSync::BatchOnline {
            state: 1,
            names: vec!["A".to_string(), "B".to_string()],
        },
        S2cFriendRelationSync::Delete {
            group_name: "Hảo hữu".to_string(),
            names: vec!["C".to_string()],
        },
        S2cFriendRelationSync::UnknownSub {
            sub_cmd: 0x77,
            payload: vec![1, 2, 3],
        },
    ];

    for pkt in packets {
        assert_eq!(pkt.opcode(), 0x3e);
        let boxed = ServerPacket::FriendRelationSync(Box::new(pkt.clone()));
        let wire = dispatcher.encode_s2c(&boxed).unwrap();
        assert_eq!(wire[0], 0x3e);
        let w_len = u32::from_le_bytes([wire[1], wire[2], wire[3], wire[4]]) as usize;
        assert_eq!(w_len + 1, wire.len());
        assert_eq!(dispatcher.decode_s2c(&wire).unwrap(), boxed);
    }

    let snapshot = S2cFriendRelationSync::Snapshot {
        header_byte: 0,
        groups: vec![S2cFriendRelationGroup {
            group: "Phối ngẫu".to_string(),
            members: vec![S2cFriendRelationMember {
                online: true,
                name: "Nương Tử".to_string(),
                friendliness: 500,
            }],
        }],
    };
    let spouse = snapshot.group_members("Phối ngẫu").unwrap();
    assert_eq!(spouse.len(), 1);
    assert_eq!(spouse[0].name, "Nương Tử");
}

#[test]
fn test_s2c_master_prentice_sync_roundtrip() {
    let mut child_node = MasterPrenticeNode::new(0x01, false);
    child_node.set_rel_time(300);
    child_node.set_role_name("Tiểu Sư Đệ");
    child_node.set_expire_offset(600);
    child_node.strings.push("task_a".to_string());
    child_node.entries.push(MasterPrenticeMapEntry {
        key: "k1".to_string(),
        data: [0x11; 17],
    });

    let mut root = MasterPrenticeNode::new(MasterPrenticeNode::FLAG_ENABLED, true);
    root.set_rel_time(-120);
    root.set_role_name("Đại Sư Huynh");
    root.set_expire_offset(86400);
    root.strings.push("note_root".to_string());
    root.entries.push(MasterPrenticeMapEntry {
        key: "m_key".to_string(),
        data: [0x22; 17],
    });
    root.children.push(MasterPrenticeChild {
        name: "Tiểu Sư Đệ".to_string(),
        node: child_node,
    });

    let packets = [
        S2cMasterPrenticeSync::FullTree {
            words: "Tôn sư trọng đạo".to_string(),
            root_name: "Đại Sư Huynh".to_string(),
            root: Box::new(root),
        },
        S2cMasterPrenticeSync::PendingList {
            entries: vec![MasterPrenticePendingEntry {
                name: "Tân Thủ".to_string(),
                rel_time: 12345,
                value: 7,
            }],
        },
        S2cMasterPrenticeSync::IncrementalUpdate {
            update_kind: 0x05,
            payload: vec![0xaa, 0xbb, 0xcc],
        },
        S2cMasterPrenticeSync::Control {
            control_kind: 0x0e,
            payload: vec![0x01, 0x02],
        },
        S2cMasterPrenticeSync::UnknownSub {
            sub_cmd: 0x19,
            payload: vec![0x99],
        },
    ];

    let mut dispatcher = ProtocolDispatcher::new();
    for pkt in packets {
        assert_eq!(pkt.opcode(), 0x7f);
        let boxed = ServerPacket::MasterPrenticeSync(Box::new(pkt.clone()));
        let wire = dispatcher.encode_s2c(&boxed).unwrap();
        assert_eq!(wire[0], 0x7f);
        let w_len = u32::from_le_bytes([wire[1], wire[2], wire[3], wire[4]]) as usize;
        assert_eq!(w_len + 1, wire.len());

        let decoded = dispatcher.decode_s2c(&wire).unwrap();
        assert_eq!(decoded, boxed);
    }

    // Verify decoded FullTree node accessors & child recursion
    let tree_pkt = S2cMasterPrenticeSync::FullTree {
        words: "Tôn sư trọng đạo".to_string(),
        root_name: "Đại Sư Huynh".to_string(),
        root: Box::new(MasterPrenticeNode::new(
            MasterPrenticeNode::FLAG_ENABLED,
            true,
        )),
    };
    let wire = dispatcher
        .encode_s2c(&ServerPacket::MasterPrenticeSync(Box::new(tree_pkt)))
        .unwrap();
    match dispatcher.decode_s2c(&wire).unwrap() {
        ServerPacket::MasterPrenticeSync(inner) => match *inner {
            S2cMasterPrenticeSync::FullTree { root, .. } => {
                assert!(root.is_enabled());
                assert!(root.online());
            }
            other => panic!("unexpected variant: {other:?}"),
        },
        other => panic!("unexpected packet: {other:?}"),
    }
}

fn wrap_s2c_u32(opcode: u8, body: &[u8]) -> Vec<u8> {
    let w_len = (4 + body.len()) as u32;
    let mut out = Vec::with_capacity(5 + body.len());
    out.push(opcode);
    out.extend_from_slice(&w_len.to_le_bytes());
    out.extend_from_slice(body);
    out
}

#[test]
fn test_s2c_friend_relation_unit_group_and_aggregation() {
    let spouse_group = S2cFriendRelationGroup {
        group: "Phối ngẫu\n".to_string(),
        members: vec![S2cFriendRelationMember {
            online: true,
            name: "Nương Tử".to_string(),
            friendliness: 500,
        }],
    };
    assert_eq!(spouse_group.unit(), "Phối ngẫu");
    assert_eq!(spouse_group.subgroup(), "");

    let friend_sub1 = S2cFriendRelationGroup {
        group: "Hảo hữu\nNhóm 1".to_string(),
        members: vec![S2cFriendRelationMember {
            online: true,
            name: "Lệnh Hồ Xung".to_string(),
            friendliness: 120,
        }],
    };
    assert_eq!(friend_sub1.unit(), "Hảo hữu");
    assert_eq!(friend_sub1.subgroup(), "Nhóm 1");

    let bare_group = S2cFriendRelationGroup {
        group: "Thân nhân".to_string(),
        members: vec![S2cFriendRelationMember {
            online: false,
            name: "Nhạc Bất Quần".to_string(),
            friendliness: 10,
        }],
    };
    assert_eq!(bare_group.unit(), "");
    assert_eq!(bare_group.subgroup(), "Thân nhân");

    let snapshot = S2cFriendRelationSync::Snapshot {
        header_byte: 0,
        groups: vec![
            spouse_group,
            friend_sub1,
            S2cFriendRelationGroup {
                group: "Hảo hữu\nNhóm 2".to_string(),
                members: vec![S2cFriendRelationMember {
                    online: false,
                    name: "Phong Thanh Dương".to_string(),
                    friendliness: 300,
                }],
            },
            bare_group,
        ],
    };

    let mut writer = PacketWriter::new();
    snapshot.encode(&mut writer).unwrap();
    let wire = writer.freeze();
    let decoded = S2cFriendRelationSync::decode(&mut PacketReader::new(&wire)).unwrap();
    assert_eq!(decoded, snapshot);

    let spouse_by_unit = decoded.group_members("Phối ngẫu").unwrap();
    assert_eq!(spouse_by_unit.len(), 1);
    assert_eq!(spouse_by_unit[0].name, "Nương Tử");
    assert_eq!(decoded.group_members("Phối ngẫu\n").unwrap().len(), 1);

    let friends_by_unit = decoded.group_members("Hảo hữu").unwrap();
    assert_eq!(friends_by_unit.len(), 2);
    assert_eq!(friends_by_unit[0].name, "Lệnh Hồ Xung");
    assert_eq!(friends_by_unit[1].name, "Phong Thanh Dương");

    let friends_sub1 = decoded.group_members("Nhóm 1").unwrap();
    assert_eq!(friends_sub1.len(), 1);
    assert_eq!(friends_sub1[0].name, "Lệnh Hồ Xung");

    let family = decoded.group_members("Thân nhân").unwrap();
    assert_eq!(family.len(), 1);
    assert_eq!(family[0].name, "Nhạc Bất Quần");

    assert_eq!(decoded.group_members(""), None);
    assert_eq!(decoded.group_members("Không tồn tại"), None);
    assert_eq!(
        S2cFriendRelationSync::Offline {
            header_byte: 0,
            reserved: 0,
            name: "A".to_string(),
        }
        .group_members("Phối ngẫu"),
        None
    );
}

#[test]
fn test_s2c_friend_relation_sync_negative_and_edge_cases() {
    // Empty snapshot (sub 0x04 + header_byte=0 + tag 0x00 end)
    let empty_snap_wire = wrap_s2c_u32(0x3e, &[0x04, 0x00, 0x00]);
    assert_eq!(
        S2cFriendRelationSync::decode(&mut PacketReader::new(&empty_snap_wire)).unwrap(),
        S2cFriendRelationSync::Snapshot {
            header_byte: 0,
            groups: Vec::new(),
        }
    );

    // Unknown stream tag rejection in sub 0x04
    let bad_tag_wire = wrap_s2c_u32(0x3e, &[0x04, 0x00, 0x03, 0x00]);
    assert!(matches!(
        S2cFriendRelationSync::decode(&mut PacketReader::new(&bad_tag_wire)),
        Err(ProtocolError::InvalidField(_))
    ));

    // Trailing byte after 0x00 end tag inside total_len
    let trailing_wire = wrap_s2c_u32(0x3e, &[0x04, 0x00, 0x00, 0xaa]);
    assert!(matches!(
        S2cFriendRelationSync::decode(&mut PacketReader::new(&trailing_wire)),
        Err(ProtocolError::LengthMismatch { opcode: 0x3e, .. })
    ));

    // sub 0x0a and sub 0x0c reject empty name strings on encode
    let empty_batch = S2cFriendRelationSync::BatchOnline {
        state: 1,
        names: vec!["Valid".to_string(), String::new()],
    };
    assert!(matches!(
        empty_batch.encode(&mut PacketWriter::new()),
        Err(ProtocolError::InvalidField(_))
    ));

    let empty_delete = S2cFriendRelationSync::Delete {
        group_name: "Hảo hữu".to_string(),
        names: vec![String::new()],
    };
    assert!(matches!(
        empty_delete.encode(&mut PacketWriter::new()),
        Err(ProtocolError::InvalidField(_))
    ));
}

#[test]
fn test_s2c_master_prentice_sync_negative_and_edge_cases() {
    // Max tree depth overflow (> 32): encode and decode both reject depth 33 (34 levels).
    let mut deep_node = MasterPrenticeNode::new(0, false);
    for _ in 0..=MasterPrenticeNode::MAX_TREE_DEPTH {
        deep_node = MasterPrenticeNode {
            raw_head: [0u8; MasterPrenticeNode::HEAD_LEN],
            raw_tail: [0u8; MasterPrenticeNode::TAIL_LEN],
            strings: Vec::new(),
            entries: Vec::new(),
            children: vec![MasterPrenticeChild {
                name: "c".to_string(),
                node: deep_node,
            }],
        };
    }
    let deep_pkt = S2cMasterPrenticeSync::FullTree {
        words: String::new(),
        root_name: "r".to_string(),
        root: Box::new(deep_node),
    };
    assert!(matches!(
        deep_pkt.encode(&mut PacketWriter::new()),
        Err(ProtocolError::InvalidField(_))
    ));

    let mut deep_body = vec![S2cMasterPrenticeSync::SUB_FULL_TREE, 0, 0];
    let header_zero = [0u8; MasterPrenticeNode::HEADER_SIZE];
    for _ in 0..=MasterPrenticeNode::MAX_TREE_DEPTH {
        deep_body.extend_from_slice(&header_zero);
        deep_body.extend_from_slice(&1i16.to_le_bytes());
        deep_body.extend_from_slice(b"c\0");
    }
    deep_body.extend_from_slice(&header_zero);
    deep_body.extend_from_slice(&0i16.to_le_bytes());
    let deep_wire = wrap_s2c_u32(0x7f, &deep_body);
    assert!(matches!(
        S2cMasterPrenticeSync::decode(&mut PacketReader::new(&deep_wire)),
        Err(ProtocolError::InvalidField(_))
    ));

    // Negative child_count in sub 0x15
    let mut neg_child_body = vec![S2cMasterPrenticeSync::SUB_FULL_TREE, 0, 0];
    neg_child_body.extend_from_slice(&header_zero);
    neg_child_body.extend_from_slice(&(-1i16).to_le_bytes());
    let neg_child_wire = wrap_s2c_u32(0x7f, &neg_child_body);
    assert!(matches!(
        S2cMasterPrenticeSync::decode(&mut PacketReader::new(&neg_child_wire)),
        Err(ProtocolError::InvalidField(_))
    ));

    // Negative count in sub 0x16
    let neg_count_wire = wrap_s2c_u32(
        0x7f,
        &[
            S2cMasterPrenticeSync::SUB_PENDING_LIST,
            0xff,
            0xff, // -1i16
        ],
    );
    assert!(matches!(
        S2cMasterPrenticeSync::decode(&mut PacketReader::new(&neg_count_wire)),
        Err(ProtocolError::InvalidField(_))
    ));

    // Truncated sub 0x17 and sub 0x18 (total_len == 6)
    for sub_cmd in [
        S2cMasterPrenticeSync::SUB_INCREMENTAL_UPDATE,
        S2cMasterPrenticeSync::SUB_CONTROL,
    ] {
        let truncated_wire = wrap_s2c_u32(0x7f, &[sub_cmd]);
        assert_eq!(truncated_wire.len(), 6);
        assert!(matches!(
            S2cMasterPrenticeSync::decode(&mut PacketReader::new(&truncated_wire)),
            Err(ProtocolError::UnexpectedEof { .. })
        ));
    }

    // Inflated counts in sub 0x15 / sub 0x16 must fail cleanly with UnexpectedEof instead of OOM
    let mut inflated_tree_body = vec![S2cMasterPrenticeSync::SUB_FULL_TREE, 0, 0];
    let mut inflated_header = [0u8; MasterPrenticeNode::HEADER_SIZE];
    inflated_header[0x5c..0x5e].copy_from_slice(&u16::MAX.to_le_bytes());
    inflated_header[0x5e..0x60].copy_from_slice(&u16::MAX.to_le_bytes());
    inflated_tree_body.extend_from_slice(&inflated_header);
    let inflated_tree_wire = wrap_s2c_u32(0x7f, &inflated_tree_body);
    assert!(matches!(
        S2cMasterPrenticeSync::decode(&mut PacketReader::new(&inflated_tree_wire)),
        Err(ProtocolError::UnexpectedEof { .. })
    ));

    let inflated_pending_wire = wrap_s2c_u32(
        0x7f,
        &[
            S2cMasterPrenticeSync::SUB_PENDING_LIST,
            0xff,
            0x7f, // i16::MAX
        ],
    );
    assert!(matches!(
        S2cMasterPrenticeSync::decode(&mut PacketReader::new(&inflated_pending_wire)),
        Err(ProtocolError::UnexpectedEof { .. })
    ));
}

#[test]
fn test_c2s_master_prentice_negative_cases() {
    // Mismatched variant/sub_cmd on encode
    let mismatched = [
        (C2sMasterPrentice::Command { sub_cmd: 0x00 }, 0x00u8),
        (
            C2sMasterPrentice::WithU32 {
                sub_cmd: 0x03,
                param: 1,
            },
            0x03,
        ),
        (
            C2sMasterPrentice::WithName {
                sub_cmd: 0x0a,
                name: "A".to_string(),
            },
            0x0a,
        ),
        (
            C2sMasterPrentice::WithNameAndU32 {
                sub_cmd: 0x02,
                name: "A".to_string(),
                param: 1,
            },
            0x02,
        ),
    ];
    for (pkt, bad_sub) in mismatched {
        assert_eq!(
            pkt.encode(&mut PacketWriter::new()),
            Err(ProtocolError::InvalidSubOpcode {
                opcode: 0x57,
                sub_opcode: bad_sub,
            })
        );
    }

    // Wrong length for valid sub_cmd on decode
    let wrong_lens = [
        (0x03u8, 7usize, 6usize),
        (0x00, 6, 10),
        (0x01, 10, 11),
        (0x02, 10, 38),
        (0x0a, 38, 42),
        (0x06, 42, 134),
    ];
    for (sub_cmd, actual_len, expected_len) in wrong_lens {
        let mut wire = vec![0u8; actual_len];
        wire[0] = 0x57;
        wire[1..5].copy_from_slice(&((actual_len - 1) as u32).to_le_bytes());
        wire[5] = sub_cmd;
        assert_eq!(
            C2sMasterPrentice::decode(&mut PacketReader::new(&wire)),
            Err(ProtocolError::LengthMismatch {
                opcode: 0x57,
                expected: expected_len,
                actual: actual_len,
            })
        );
    }
}

#[test]
fn test_ib_shop_c2s_builders_wire_bytes() {
    let mut w = PacketWriter::new();
    let sorts = C2sNotify::ib_shop_request_sorts();
    sorts.encode(&mut w).unwrap();
    assert_eq!(w.as_slice(), &[0x26, 0x23, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(
        C2sNotify::decode(&mut PacketReader::new(w.as_slice())).unwrap(),
        sorts
    );

    let mut w = PacketWriter::new();
    let page = C2sNotify::ib_shop_request_page(2, 5);
    page.encode(&mut w).unwrap();
    assert_eq!(w.as_slice(), &[0x26, 0x21, 0x02, 0x05, 0x00, 0x00]);
    assert_eq!(
        C2sNotify::decode(&mut PacketReader::new(w.as_slice())).unwrap(),
        page
    );

    let mut w = PacketWriter::new();
    let buy = C2sNotifyBig::ib_shop_buy(1, 3, 0x0102, 250);
    buy.encode(&mut w).unwrap();
    assert_eq!(
        w.as_slice(),
        &[0x55, 0x00, 0x01, 0x03, 0x02, 0x01, 0xfa, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        C2sNotifyBig::decode(&mut PacketReader::new(w.as_slice())).unwrap(),
        buy
    );
}

#[test]
fn test_s2c_interactive_packets_roundtrip_and_dispatcher() {
    let cases: [(ServerPacket, &[u8]); 4] = [
        (
            ServerPacket::InteractiveRequest(S2cInteractiveRequest {
                action_id: 4,
                requester_id: 0x1122_3344,
            }),
            &[0x52, 0x04, 0x44, 0x33, 0x22, 0x11],
        ),
        (
            ServerPacket::InteractiveResponse(S2cInteractiveResponse {
                action_id: 4,
                requester_id: 0x1122_3344,
                target_id: 0x5566_7788,
                reply: 1,
            }),
            &[
                0x53, 0x04, 0x44, 0x33, 0x22, 0x11, 0x88, 0x77, 0x66, 0x55, 0x01,
            ],
        ),
        (
            ServerPacket::InteractiveCleanSync(S2cInteractiveCleanSync {
                id1: 0x0102_0304,
                id2: 0x0506_0708,
            }),
            &[0x54, 0x04, 0x03, 0x02, 0x01, 0x08, 0x07, 0x06, 0x05],
        ),
        (
            ServerPacket::InteractiveFlagSync(S2cInteractiveFlagSync {
                entity_id: 0x0a0b_0c0d,
                flag_val: 0x2000_0000,
            }),
            &[0x7d, 0x0d, 0x0c, 0x0b, 0x0a, 0x00, 0x00, 0x00, 0x20],
        ),
    ];
    let mut dispatcher = ProtocolDispatcher::new();

    for (packet, wire) in cases {
        assert_eq!(packet.opcode(), wire[0]);
        let encoded = dispatcher.encode_s2c(&packet).unwrap();
        assert_eq!(encoded.as_ref(), wire);
        assert_eq!(dispatcher.decode_s2c(&encoded), Ok(packet));
    }

    assert_eq!(dispatcher.stats().unknown_s2c_opcodes, 0);
    assert!(std::mem::size_of::<ServerPacket>() <= 64);
}

#[test]
fn test_s2c_interactive_packets_reject_wrong_opcode_and_length() {
    fn check_malformed<T: DecodePacket>(
        dispatcher: &mut ProtocolDispatcher,
        opcode: u8,
        expected: usize,
    ) {
        let mut frame = vec![0xff; expected];
        assert_eq!(
            T::decode(&mut PacketReader::new(&frame)).err(),
            Some(ProtocolError::UnknownS2cOpcode(0xff)),
            "wrong opcode for {opcode:#04x}"
        );
        frame[0] = opcode;
        frame.push(0);

        for actual in [expected - 1, expected + 1] {
            let malformed = &frame[..actual];
            assert_eq!(
                T::decode(&mut PacketReader::new(malformed)).err(),
                Some(ProtocolError::LengthMismatch {
                    opcode,
                    expected,
                    actual,
                })
            );
            let error = if actual < expected {
                ProtocolError::UnexpectedEof { expected, actual }
            } else {
                ProtocolError::LengthMismatch {
                    opcode,
                    expected,
                    actual,
                }
            };
            assert_eq!(dispatcher.decode_s2c(malformed), Err(error));
        }
    }

    let mut dispatcher = ProtocolDispatcher::new();
    check_malformed::<S2cInteractiveRequest>(&mut dispatcher, 0x52, 6);
    check_malformed::<S2cInteractiveResponse>(&mut dispatcher, 0x53, 11);
    check_malformed::<S2cInteractiveCleanSync>(&mut dispatcher, 0x54, 9);
    check_malformed::<S2cInteractiveFlagSync>(&mut dispatcher, 0x7d, 9);
}
