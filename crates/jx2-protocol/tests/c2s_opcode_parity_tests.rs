use jx2_protocol::{
    validate_c2s_frame, C2sAgentRequire, C2sDynChannelMsg, C2sFightTeamNotify, C2sFriendRelation,
    C2sGetNewbieGift, C2sQueryPlayerPos, C2sRollAItem, C2sSyncCompList, C2sSyncRequire,
    C2sWantedBossHandler, ClientPacket, DecodePacket, PacketReader, ProtocolDispatcher,
    ProtocolError,
};

fn assert_roundtrip(packet: ClientPacket, wire: &[u8]) {
    let mut dispatcher = ProtocolDispatcher::new();
    assert_eq!(packet.opcode(), wire[0]);
    let encoded = dispatcher.encode_c2s(&packet).unwrap();
    assert_eq!(encoded.as_ref(), wire);
    assert_eq!(validate_c2s_frame(&encoded).unwrap(), wire.len());
    assert_eq!(dispatcher.decode_c2s(&encoded).unwrap(), packet);

    for end in 1..wire.len() {
        assert!(
            matches!(
                dispatcher.decode_c2s(&wire[..end]),
                Err(ProtocolError::LengthMismatch { .. } | ProtocolError::UnexpectedEof { .. })
            ),
            "opcode {:#04x} with {end}/{} bytes",
            wire[0],
            wire.len(),
        );
    }
    let mut trailing = wire.to_vec();
    trailing.push(0xab);
    assert!(matches!(
        dispatcher.decode_c2s(&trailing),
        Err(ProtocolError::LengthMismatch { opcode, expected, actual })
            if opcode == wire[0] && expected == wire.len() && actual == trailing.len()
    ));
}

fn friend(packet: C2sFriendRelation) -> ClientPacket {
    ClientPacket::FriendRelation(Box::new(packet))
}

#[test]
fn fixed_opcodes_match_wire_frames() {
    assert_roundtrip(
        ClientPacket::SyncCompList(C2sSyncCompList {
            sub_cmd: 0x9a,
            param: 0x1234_5678,
        }),
        &[0x47, 0x9a, 0x78, 0x56, 0x34, 0x12],
    );
    assert_roundtrip(
        ClientPacket::RollAItem(C2sRollAItem {
            action: 2,
            roll_id: 0x1234_5678,
            item_id: 0x90ab_cdef,
        }),
        &[0x52, 2, 0x78, 0x56, 0x34, 0x12, 0xef, 0xcd, 0xab, 0x90],
    );
    assert_roundtrip(
        ClientPacket::QueryPlayerPos(C2sQueryPlayerPos {
            payload: std::array::from_fn(|index| index as u8),
        }),
        &[
            0x5f, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22,
            23, 24, 25, 26, 27, 28, 29, 30, 31,
        ],
    );
    assert_roundtrip(
        ClientPacket::GetNewbieGift(C2sGetNewbieGift {
            gift_id: 0x1234_5678,
        }),
        &[0x60, 0x78, 0x56, 0x34, 0x12],
    );
}

#[test]
fn direct_fixed_decoders_check_opcode_and_trailing_bytes() {
    assert!(matches!(
        C2sSyncCompList::decode(&mut PacketReader::new(&[0x60, 0, 0, 0, 0, 0])),
        Err(ProtocolError::UnknownC2sOpcode(0x60))
    ));
    assert!(matches!(
        C2sSyncCompList::decode(&mut PacketReader::new(&[0x47, 0, 0, 0, 0, 0, 0])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x47,
            expected: 6,
            actual: 7
        })
    ));
}

#[test]
fn variable_opcodes_match_wire_frames() {
    assert_roundtrip(
        ClientPacket::DynChannelMsg(C2sDynChannelMsg {
            sub_cmd: 0x81,
            payload: vec![0xfa, 0, 0xce],
        }),
        &[0x4b, 8, 0, 0, 0, 0x81, 0xfa, 0, 0xce],
    );
    assert_roundtrip(
        ClientPacket::SyncRequire(C2sSyncRequire {
            sub_cmd: 0x83,
            payload: vec![0xfb, 0xcd],
        }),
        &[0x66, 7, 0, 0, 0, 0x83, 0xfb, 0xcd],
    );
    assert_roundtrip(
        ClientPacket::AgentRequire(C2sAgentRequire {
            sub_cmd: 0x85,
            payload: vec![],
        }),
        &[0x67, 5, 0, 0, 0, 0x85],
    );
    assert_roundtrip(
        ClientPacket::FightTeamNotify(C2sFightTeamNotify {
            sub_cmd: 0x10,
            team_id: 0x0123_4567_89ab_cdef,
            body: vec![0xff, 0x80, 0],
        }),
        &[
            0x68, 16, 0, 0, 0, 0x10, 0xef, 0xcd, 0xab, 0x89, 0x67, 0x45, 0x23, 0x01, 0xff, 0x80, 0,
        ],
    );
    assert_roundtrip(
        ClientPacket::WantedBossHandler(C2sWantedBossHandler {
            sub_cmd: 5,
            reserved: 0x1234,
            param1: 0x5678_90ab,
            param2: 0xcdef_0123,
            param3: 0x4567_890a,
        }),
        &[
            0x6a, 19, 0, 0, 0, 5, 0x34, 0x12, 0xab, 0x90, 0x78, 0x56, 0x23, 0x01, 0xef, 0xcd, 0x0a,
            0x89, 0x67, 0x45,
        ],
    );
}

#[test]
fn inner_lengths_are_checked_after_frame_validation() {
    let mut dispatcher = ProtocolDispatcher::new();
    for (opcode, actual, expected) in [(0x68, 13, 14), (0x6a, 19, 20)] {
        let mut wire = vec![0; actual];
        wire[0] = opcode;
        wire[1] = (actual - 1) as u8;
        assert_eq!(validate_c2s_frame(&wire).unwrap(), actual);
        assert!(matches!(
            dispatcher.decode_c2s(&wire),
            Err(ProtocolError::LengthMismatch { opcode: op, expected: exp, actual: len })
                if op == opcode && exp == expected && len == actual
        ));
    }
    let mut wire = [0; 21];
    wire[0] = 0x6a;
    wire[1] = 20;
    assert_eq!(validate_c2s_frame(&wire).unwrap(), 21);
    assert!(matches!(
        dispatcher.decode_c2s(&wire),
        Err(ProtocolError::PacketTooLarge {
            actual: 21,
            max: 20
        })
    ));
}

#[test]
fn friend_relation_subcommands_match_wire_frames() {
    assert_roundtrip(
        friend(C2sFriendRelation::InviteRequest {
            param: 0x1234_5678,
            name: "Võ".into(),
        }),
        &[
            0x72, 13, 0, 0, 0, 0, 0x78, 0x56, 0x34, 0x12, 2, b'V', 0xe2, 0,
        ],
    );
    assert_roundtrip(
        friend(C2sFriendRelation::InviteReply {
            reply_flag: 2,
            name: "".into(),
        }),
        &[0x72, 11, 0, 0, 0, 1, 2, 0, 0, 0, 0, 0],
    );
    assert_roundtrip(
        friend(C2sFriendRelation::GroupBatch {
            unit_group: "Võ".into(),
            members: vec!["A".into(), "B".into()],
        }),
        &[
            0x72, 16, 0, 0, 0, 2, 1, b'V', 0xe2, 0, 2, b'A', 0, 2, b'B', 0, 0,
        ],
    );
    assert_roundtrip(
        friend(C2sFriendRelation::SyncRequest {
            flags: [0x55, 0xaa],
        }),
        &[0x72, 7, 0, 0, 0, 3, 0x55, 0xaa],
    );
    assert_roundtrip(
        friend(C2sFriendRelation::AddRelation {
            rel_code: 4,
            name: "A".into(),
        }),
        &[0x72, 12, 0, 0, 0, 8, 4, 0, 0, 0, 1, b'A', 0],
    );
    assert_roundtrip(
        friend(C2sFriendRelation::SetFlag { flag: 0x80 }),
        &[0x72, 6, 0, 0, 0, 0x0d, 0x80],
    );
    assert_roundtrip(
        friend(C2sFriendRelation::Other {
            sub_cmd: 0x44,
            payload: vec![0x80, 0],
        }),
        &[0x72, 7, 0, 0, 0, 0x44, 0x80, 0],
    );
}

#[test]
fn friend_relation_checks_subcommand_lengths_and_accepts_any_named_trailing_byte() {
    let mut dispatcher = ProtocolDispatcher::new();
    for sub_cmd in [0x00, 0x01, 0x08] {
        let wire = [0x72, 11, 0, 0, 0, sub_cmd, 1, 0, 0, 0, 0, 0x91];
        let expected = match sub_cmd {
            0x00 => C2sFriendRelation::InviteRequest {
                param: 1,
                name: String::new(),
            },
            0x01 => C2sFriendRelation::InviteReply {
                reply_flag: 1,
                name: String::new(),
            },
            _ => C2sFriendRelation::AddRelation {
                rel_code: 1,
                name: String::new(),
            },
        };
        assert_eq!(dispatcher.decode_c2s(&wire).unwrap(), friend(expected));
        let mut invalid_length = wire;
        invalid_length[10] = 1;
        assert!(matches!(
            dispatcher.decode_c2s(&invalid_length),
            Err(ProtocolError::LengthMismatch {
                opcode: 0x72,
                expected: 13,
                actual: 12
            })
        ));
    }
    for (sub_cmd, actual, expected) in [(0, 11, 12), (2, 8, 9), (3, 7, 8), (0x0d, 8, 7)] {
        let mut wire = vec![0; actual];
        wire[0] = 0x72;
        wire[1] = (actual - 1) as u8;
        wire[5] = sub_cmd;
        assert_eq!(validate_c2s_frame(&wire).unwrap(), actual);
        assert!(
            matches!(dispatcher.decode_c2s(&wire), Err(ProtocolError::LengthMismatch { opcode: 0x72, expected: exp, actual: len }) if exp == expected && len == actual)
        );
    }
}

#[test]
fn group_batch_rejects_bad_markers_missing_delimiters_and_trailing_bytes() {
    let mut dispatcher = ProtocolDispatcher::new();
    for wire in [
        [0x72, 8, 0, 0, 0, 2, 3, 0, 0],
        [0x72, 8, 0, 0, 0, 2, 1, 0, 3],
    ] {
        assert!(matches!(
            dispatcher.decode_c2s(&wire),
            Err(ProtocolError::InvalidField(_))
        ));
    }
    for wire in [
        [0x72, 8, 0, 0, 0, 2, 1, b'A', b'B'],
        [0x72, 8, 0, 0, 0, 2, 1, b'A', 0],
        [0x72, 8, 0, 0, 0, 2, 1, 0, 2],
    ] {
        assert!(matches!(
            dispatcher.decode_c2s(&wire),
            Err(ProtocolError::UnexpectedEof { .. })
        ));
    }
    let wire = [0x72, 9, 0, 0, 0, 2, 1, 0, 0, 0];
    assert!(matches!(
        dispatcher.decode_c2s(&wire),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x72,
            expected: 9,
            actual: 10
        })
    ));
}

#[test]
fn friend_relation_encode_keeps_supplied_nuls_and_other_subcommand() {
    let mut dispatcher = ProtocolDispatcher::new();
    let batch = friend(C2sFriendRelation::GroupBatch {
        unit_group: "\0".into(),
        members: vec!["\0".into()],
    });
    assert_eq!(
        dispatcher.encode_c2s(&batch).unwrap().as_ref(),
        &[0x72, 12, 0, 0, 0, 2, 1, 0, 0, 2, 0, 0, 0]
    );
    let other = friend(C2sFriendRelation::Other {
        sub_cmd: 3,
        payload: vec![0x55, 0xaa],
    });
    assert_eq!(
        dispatcher.encode_c2s(&other).unwrap().as_ref(),
        &[0x72, 7, 0, 0, 0, 3, 0x55, 0xaa]
    );
}

#[test]
fn variable_packet_and_name_size_caps_apply_to_encoded_lengths() {
    let mut dispatcher = ProtocolDispatcher::new();
    let max_size = 65_536;
    let max_packet = ClientPacket::DynChannelMsg(C2sDynChannelMsg {
        sub_cmd: 0,
        payload: vec![0; max_size - 6],
    });
    let encoded = dispatcher.encode_c2s(&max_packet).unwrap();
    assert_eq!(&encoded[..6], &[0x4b, 0xff, 0xff, 0, 0, 0]);
    assert_eq!(validate_c2s_frame(&encoded).unwrap(), max_size);
    assert_eq!(dispatcher.decode_c2s(&encoded).unwrap(), max_packet);

    for packet in [
        ClientPacket::DynChannelMsg(C2sDynChannelMsg {
            sub_cmd: 0,
            payload: vec![0; max_size - 5],
        }),
        ClientPacket::SyncRequire(C2sSyncRequire {
            sub_cmd: 0,
            payload: vec![0; max_size - 5],
        }),
        ClientPacket::AgentRequire(C2sAgentRequire {
            sub_cmd: 0,
            payload: vec![0; max_size - 5],
        }),
        ClientPacket::FightTeamNotify(C2sFightTeamNotify {
            sub_cmd: 0,
            team_id: 0,
            body: vec![0; max_size - 13],
        }),
        friend(C2sFriendRelation::GroupBatch {
            unit_group: "".into(),
            members: vec!["A".repeat(max_size - 10)],
        }),
        friend(C2sFriendRelation::Other {
            sub_cmd: 0x44,
            payload: vec![0; max_size - 5],
        }),
    ] {
        assert!(matches!(
            dispatcher.encode_c2s(&packet),
            Err(ProtocolError::PacketTooLarge {
                actual: 65_537,
                max: 65_536
            })
        ));
    }

    let named = friend(C2sFriendRelation::InviteRequest {
        param: 0,
        name: "õ".repeat(255),
    });
    let encoded = dispatcher.encode_c2s(&named).unwrap();
    assert_eq!(encoded[10], 255);
    assert_eq!(dispatcher.decode_c2s(&encoded).unwrap(), named);
    let oversize_name = friend(C2sFriendRelation::InviteRequest {
        param: 0,
        name: "õ".repeat(256),
    });
    assert!(matches!(
        dispatcher.encode_c2s(&oversize_name),
        Err(ProtocolError::PacketTooLarge {
            actual: 256,
            max: 255
        })
    ));
}

#[test]
fn ping_echo_and_fixed_null_slots_dispatch_as_raw_unknown() {
    let mut dispatcher = ProtocolDispatcher::new();
    for (opcode, len) in [(0x4f, 9), (0x5d, 1), (0x5e, 33)] {
        let mut frame = vec![0; len];
        frame[0] = opcode;
        assert_eq!(validate_c2s_frame(&frame).unwrap(), len);
        assert!(
            matches!(dispatcher.decode_c2s(&frame).unwrap(), ClientPacket::RawUnknown { opcode: op, payload } if op == opcode && payload.as_ref() == &frame[1..])
        );
    }
}
