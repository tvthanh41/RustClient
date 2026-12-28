use jx2_protocol::opcode::{s2c_spec_for_opcode, PacketLengthSpec};
use jx2_protocol::{
    DecodePacket, PacketReader, ProtocolDispatcher, ProtocolError, S2cActiveOpaquePacket,
    S2cBinaryNoOp, S2cInteractiveCleanSync, S2cInteractiveFlagSync, S2cInteractiveRequest,
    S2cInteractiveResponse, S2cNpcPlayerSync, S2cSpecialCaseFrame, S2cTimerStateSync,
    S2cUnusedNullSlot, ServerPacket,
};

#[test]
fn all_57_non_mail_untasked_opcodes_roundtrip_without_raw_unknown() {
    assert!(
        std::mem::size_of::<ServerPacket>() <= 64,
        "ServerPacket size {} exceeds 64 bytes",
        std::mem::size_of::<ServerPacket>()
    );

    const NON_MAIL_UNMATCHED_OPCODES: [u8; 56] = [
        0x30, 0x3c, 0x3f, 0x49, 0x4e, 0x52, 0x53, 0x54, 0x56, 0x57, 0x5a, 0x5c, 0x5f, 0x61, 0x63,
        0x68, 0x6b, 0x6f, 0x72, 0x73, 0x77, 0x79, 0x7b, 0x7d, 0x83, 0x84, 0x85, 0x86, 0x8a, 0x8b,
        0x8c, 0x8e, 0x8f, 0x90, 0x91, 0x93, 0x94, 0x95, 0x96, 0x97, 0x99, 0x9a, 0x9c, 0x9e, 0x9f,
        0xa0, 0xa1, 0xa2, 0xa3, 0xa5, 0xa7, 0xa8, 0xa9, 0xaa, 0xab, 0xac,
    ];

    let mut dispatcher = ProtocolDispatcher::new();

    for opcode in NON_MAIL_UNMATCHED_OPCODES {
        let spec = s2c_spec_for_opcode(opcode)
            .unwrap_or_else(|| panic!("missing S2C spec for {opcode:#04x}"));
        let packet = match opcode {
            0x3f | 0x5a | 0x6f => ServerPacket::UnusedNullSlot(S2cUnusedNullSlot {
                opcode,
                payload: vec![0x10, 0x20, 0x30, 0x40],
            }),
            0x6b => ServerPacket::BinaryNoOp(S2cBinaryNoOp {
                payload: [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa],
            }),
            0x3c => ServerPacket::SpecialCaseFrame(S2cSpecialCaseFrame {
                opcode,
                payload: vec![0x5c; 22],
            }),
            0x8a => ServerPacket::SpecialCaseFrame(S2cSpecialCaseFrame {
                opcode,
                payload: vec![0x8a; 9],
            }),
            0x7b | 0x97 => ServerPacket::TimerStateSync(S2cTimerStateSync { opcode }),
            0x52 => ServerPacket::InteractiveRequest(S2cInteractiveRequest {
                action_id: 2,
                requester_id: 38,
            }),
            0x53 => ServerPacket::InteractiveResponse(S2cInteractiveResponse {
                action_id: 5,
                requester_id: 38,
                target_id: 41,
                reply: 0,
            }),
            0x54 => {
                ServerPacket::InteractiveCleanSync(S2cInteractiveCleanSync { id1: 38, id2: 41 })
            }
            0x7d => ServerPacket::InteractiveFlagSync(S2cInteractiveFlagSync {
                entity_id: 41,
                flag_val: 0,
            }),
            _ => {
                let (is_variable, payload) = match spec {
                    PacketLengthSpec::Fixed(total_len) => {
                        let body_len = total_len
                            .checked_sub(1)
                            .unwrap_or_else(|| panic!("invalid fixed size for {opcode:#04x}"));
                        let payload = (0..body_len)
                            .map(|idx| (idx as u8).wrapping_mul(3).wrapping_add(opcode))
                            .collect();
                        (false, payload)
                    }
                    PacketLengthSpec::VariableU32AtOffset1 { min_size, .. } => {
                        let body_len = min_size.saturating_sub(5) + 2;
                        let payload = (0..body_len)
                            .map(|idx| (idx as u8).wrapping_mul(5).wrapping_add(opcode))
                            .collect();
                        (true, payload)
                    }
                    other => panic!("opcode {opcode:#04x}: unexpected spec {other:?}"),
                };
                ServerPacket::ActiveOpaque(S2cActiveOpaquePacket {
                    opcode,
                    is_variable,
                    payload,
                })
            }
        };

        assert_eq!(packet.opcode(), opcode);
        let encoded = dispatcher
            .encode_s2c(&packet)
            .unwrap_or_else(|err| panic!("encode failed for {opcode:#04x}: {err}"));
        assert_eq!(encoded[0], opcode);
        match spec {
            PacketLengthSpec::Fixed(expected) => {
                assert_eq!(encoded.len(), expected, "opcode {opcode:#04x}");
            }
            PacketLengthSpec::VariableU32AtOffset1 { min_size, max_size } => {
                assert!(encoded.len() >= min_size && encoded.len() <= max_size);
                let w_len =
                    u32::from_le_bytes([encoded[1], encoded[2], encoded[3], encoded[4]]) as usize;
                assert_eq!(w_len + 1, encoded.len(), "opcode {opcode:#04x} wLen");
            }
            other => panic!("opcode {opcode:#04x}: unexpected spec {other:?}"),
        }

        let decoded = dispatcher
            .decode_s2c(&encoded)
            .unwrap_or_else(|err| panic!("decode failed for {opcode:#04x}: {err}"));
        assert_eq!(decoded, packet, "roundtrip mismatch for {opcode:#04x}");
    }

    // `0x58` is the 57th non-mail §2 opcode and already decodes as typed `NpcPlayerSync`.
    let npc_player = ServerPacket::NpcPlayerSync(Box::<S2cNpcPlayerSync>::default());
    let encoded_58 = dispatcher.encode_s2c(&npc_player).expect("encode 0x58");
    assert_eq!(encoded_58[0], 0x58);
    assert_eq!(encoded_58.len(), 77);
    let decoded_58 = dispatcher.decode_s2c(&encoded_58).expect("decode 0x58");
    assert!(matches!(decoded_58, ServerPacket::NpcPlayerSync(_)));
    assert_eq!(decoded_58, npc_player);

    assert_eq!(dispatcher.stats().unknown_s2c_opcodes, 0);
    assert_eq!(dispatcher.stats().error_count, 0);
}

#[test]
fn truncated_and_oversized_remaining_s2c_frames_return_errors() {
    let mut dispatcher = ProtocolDispatcher::new();

    for &(opcode, valid_len) in &[(0x30u8, 7usize), (0x3c, 23), (0x6b, 11), (0x8a, 10)] {
        let truncated = vec![opcode; valid_len - 1];
        assert_eq!(
            dispatcher.decode_s2c(&truncated),
            Err(ProtocolError::UnexpectedEof {
                expected: valid_len,
                actual: valid_len - 1,
            }),
            "truncated fixed opcode {opcode:#04x}"
        );

        let oversized = vec![opcode; valid_len + 1];
        assert_eq!(
            dispatcher.decode_s2c(&oversized),
            Err(ProtocolError::LengthMismatch {
                opcode,
                expected: valid_len,
                actual: valid_len + 1,
            }),
            "oversized fixed opcode {opcode:#04x}"
        );
    }

    for &(opcode, declared_total, actual_len) in
        &[(0x3fu8, 9usize, 8usize), (0x61, 11, 8), (0xa7, 21, 10)]
    {
        let mut frame = vec![0u8; actual_len];
        frame[0] = opcode;
        frame[1..5].copy_from_slice(&((declared_total - 1) as u32).to_le_bytes());
        assert_eq!(
            dispatcher.decode_s2c(&frame),
            Err(ProtocolError::UnexpectedEof {
                expected: declared_total,
                actual: actual_len,
            }),
            "truncated variable opcode {opcode:#04x}"
        );
    }

    assert_eq!(
        dispatcher.decode_s2c(&[0x3fu8, 3, 0, 0, 0]),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x3f,
            expected: 5,
            actual: 4,
        })
    );
    assert_eq!(
        dispatcher.decode_s2c(&[0xa7u8, 0x00, 0x00, 0x01, 0x00]),
        Err(ProtocolError::PacketTooLarge {
            actual: 65537,
            max: 65536,
        })
    );
    let mut trailing = vec![0u8; 10];
    trailing[0] = 0x3f;
    trailing[1..5].copy_from_slice(&8u32.to_le_bytes());
    assert_eq!(
        dispatcher.decode_s2c(&trailing),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x3f,
            expected: 9,
            actual: 10,
        })
    );

    for opcode in [0x3fu8, 0x5a, 0x6f] {
        let empty_frame = [opcode, 4, 0, 0, 0];
        assert_eq!(
            dispatcher.decode_s2c(&empty_frame),
            Ok(ServerPacket::UnusedNullSlot(S2cUnusedNullSlot {
                opcode,
                payload: Vec::new(),
            }))
        );

        let with_payload = [opcode, 8, 0, 0, 0, 0xde, 0xad, 0xbe, 0xef];
        assert_eq!(
            dispatcher.decode_s2c(&with_payload),
            Ok(ServerPacket::UnusedNullSlot(S2cUnusedNullSlot {
                opcode,
                payload: vec![0xde, 0xad, 0xbe, 0xef],
            }))
        );
    }

    let mut wrong_opcode = PacketReader::new(&[0x30, 4, 0, 0, 0]);
    assert_eq!(
        S2cUnusedNullSlot::decode(&mut wrong_opcode),
        Err(ProtocolError::UnknownS2cOpcode(0x30))
    );

    let mut fixed_short = PacketReader::new(&[0x30; 6]);
    assert_eq!(
        S2cActiveOpaquePacket::decode(&mut fixed_short),
        Err(ProtocolError::UnexpectedEof {
            expected: 7,
            actual: 6,
        })
    );

    let mut var_short = PacketReader::new(&[0x61, 10, 0, 0, 0, 1, 2]);
    assert_eq!(
        S2cActiveOpaquePacket::decode(&mut var_short),
        Err(ProtocolError::UnexpectedEof {
            expected: 11,
            actual: 7,
        })
    );
}
